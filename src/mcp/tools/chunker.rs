//! Experimental semantic chunking tool (RES-001)
//!
//! Implements gradient ascent binary partitioning to find natural
//! semantic boundaries in text using embedding distance.

use raggy::{
    embeddings::{FastEmbedConfig, FastEmbedModel, ProviderConfig},
    Embedder, EmbeddingProvider, FastEmbedProvider,
};
use rmcp::{
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    schemars::{self, JsonSchema},
    tool, tool_router, ErrorData as McpError,
};
use serde::{Deserialize, Serialize};
use std::fs;

use crate::mcp::NvimMcpServer;

// ============================================================================
// Embedder Factory
// ============================================================================

fn create_embedder() -> Result<Embedder<FastEmbedProvider>, McpError> {
    let config = ProviderConfig::FastEmbed(FastEmbedConfig {
        model: FastEmbedModel::BGESmallENV15,
        show_download_progress: true,
        cache_dir: None,
    });
    let provider = FastEmbedProvider::new(config)
        .map_err(|e| McpError::internal_error(format!("Failed to init embedder: {}", e), None))?;
    Ok(Embedder::new(provider))
}

// ============================================================================
// Parameters
// ============================================================================

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChunkTextParams {
    /// Path to the text file to chunk
    pub file_path: String,
    /// Minimum chunk size in characters (default: 100)
    #[serde(default = "default_min_size")]
    pub min_size: usize,
    /// Distance threshold - below this, no semantic boundary (default: 0.3)
    #[serde(default = "default_distance_threshold")]
    pub distance_threshold: f32,
    /// Gradient sampling delta in characters (default: 50)
    #[serde(default = "default_delta")]
    pub delta: usize,
    /// Convergence tolerance for gradient (default: 0.01)
    #[serde(default = "default_tolerance")]
    pub tolerance: f32,
}

fn default_min_size() -> usize { 100 }
fn default_distance_threshold() -> f32 { 0.28 }
fn default_delta() -> usize { 50 }
fn default_tolerance() -> f32 { 0.01 }

// ============================================================================
// Response Types
// ============================================================================

#[derive(Debug, Serialize)]
pub struct ChunkResult {
    pub file: String,
    pub chunks: Vec<ChunkSummary>,
    pub metrics: ChunkMetrics,
}

#[derive(Debug, Serialize)]
pub struct ChunkSummary {
    pub index: usize,
    pub start: usize,
    pub end: usize,
    pub size: usize,
    /// First 100 chars of the chunk
    pub preview: String,
}


#[derive(Debug, Serialize)]
pub struct ChunkMetrics {
    pub total_chunks: usize,
    pub total_embeddings: usize,
    pub avg_chunk_size: f32,
    pub min_chunk_size: usize,
    pub max_chunk_size: usize,
}

// ============================================================================
// Algorithm Implementation
// ============================================================================

struct ChunkerState {
    embeddings_computed: usize,
}

impl ChunkerState {
    fn new() -> Self {
        Self { embeddings_computed: 0 }
    }
}

/// Compute cosine distance between two vectors
fn cosine_distance(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        return 1.0; // Max distance if either vector is zero
    }

    1.0 - (dot / (norm_a * norm_b))
}

/// Compute embedding distance at a split position
fn embedding_distance_at(
    text: &str,
    split_pos: usize,
    embedder: &Embedder<FastEmbedProvider>,
    state: &mut ChunkerState,
) -> Result<f32, McpError> {
    // Ensure we're on a valid UTF-8 char boundary
    let split_pos = floor_char_boundary(text, split_pos);
    let left = &text[..split_pos];
    let right = &text[split_pos..];

    let left_vec = embedder.embed(left)
        .map_err(|e| McpError::internal_error(format!("Embed error: {}", e), None))?;
    let right_vec = embedder.embed(right)
        .map_err(|e| McpError::internal_error(format!("Embed error: {}", e), None))?;

    state.embeddings_computed += 2;

    Ok(cosine_distance(&left_vec, &right_vec))
}

/// Find nearest valid UTF-8 char boundary at or before pos
fn floor_char_boundary(text: &str, pos: usize) -> usize {
    let mut p = pos.min(text.len());
    while p > 0 && !text.is_char_boundary(p) {
        p -= 1;
    }
    p
}

/// Snap position to nearest sentence/word boundary (UTF-8 safe)
fn snap_to_boundary(text: &str, pos: usize) -> usize {
    let len = text.len();
    let pos = floor_char_boundary(text, pos.min(len));

    // Search backwards for sentence end
    for (i, c) in text[..pos].char_indices().rev() {
        if c == '.' || c == '!' || c == '?' || c == '\n' {
            return i + c.len_utf8();
        }
    }

    // Fall back to word boundary
    for (i, c) in text[..pos].char_indices().rev() {
        if c == ' ' || c == '\n' {
            return i + c.len_utf8();
        }
    }

    pos
}

/// Find the split position that maximizes embedding distance
/// Uses gradient ascent: start at midpoint, move toward higher distance
fn find_best_split(
    text: &str,
    min_size: usize,
    delta: usize,
    embedder: &Embedder<FastEmbedProvider>,
    state: &mut ChunkerState,
) -> Result<usize, McpError> {
    let n = text.len();
    let mut pos = n / 2;

    // Need room to sample left and right
    if n < min_size * 2 + delta * 2 {
        return Ok(snap_to_boundary(text, pos));
    }

    let max_iterations = 5;
    let mut last_direction: Option<bool> = None;

    for _i in 0..max_iterations {
        // Sample positions: current - delta and current + delta
        let left_pos = pos.saturating_sub(delta).max(min_size);
        let right_pos = (pos + delta).min(n.saturating_sub(min_size));

        // Need valid positions
        if left_pos >= right_pos {
            break;
        }

        let d_left = embedding_distance_at(text, left_pos, embedder, state)?;
        let d_right = embedding_distance_at(text, right_pos, embedder, state)?;

        // Move toward higher distance
        let go_right = d_right > d_left;

        // Direction reversal = found local maximum
        if let Some(prev) = last_direction {
            if prev != go_right {
                break;
            }
        }
        last_direction = Some(go_right);

        // Move
        if go_right {
            pos = (pos + delta).min(n.saturating_sub(min_size));
        } else {
            pos = pos.saturating_sub(delta).max(min_size);
        }
    }

    Ok(snap_to_boundary(text, pos))
}

const MAX_RECURSION_DEPTH: usize = 10;

/// Recursive semantic chunking
fn find_chunks_recursive(
    text: &str,
    offset: usize,
    depth: usize,
    embedder: &Embedder<FastEmbedProvider>,
    min_size: usize,
    delta: usize,
    distance_threshold: f32,
    state: &mut ChunkerState,
    chunks: &mut Vec<(usize, usize)>,
) -> Result<(), McpError> {
    // Stop conditions: too small, or max depth reached
    if text.len() < min_size * 2 || depth >= MAX_RECURSION_DEPTH {
        chunks.push((offset, offset + text.len()));
        return Ok(());
    }

    // Find best split using gradient search
    let split_pos = find_best_split(text, min_size, delta, embedder, state)?;

    // Ensure valid split
    if split_pos < min_size || split_pos > text.len() - min_size {
        chunks.push((offset, offset + text.len()));
        return Ok(());
    }

    // Check distance at split point
    let distance = embedding_distance_at(text, split_pos, embedder, state)?;

    if distance < distance_threshold {
        chunks.push((offset, offset + text.len()));
        return Ok(());
    }

    // Recurse on both halves
    let left = &text[..split_pos];
    let right = &text[split_pos..];

    find_chunks_recursive(left, offset, depth + 1, embedder, min_size, delta, distance_threshold, state, chunks)?;
    find_chunks_recursive(right, offset + split_pos, depth + 1, embedder, min_size, delta, distance_threshold, state, chunks)?;

    Ok(())
}

// ============================================================================
// MCP Tool
// ============================================================================

#[tool_router(router = chunker_tools, vis = "pub(crate)")]
impl NvimMcpServer {
    #[tool(
        description = "Experimental: Chunk a file using semantic binary partitioning (RES-001). Reads from file_path and writes summary to chunker-output.json in the same directory."
    )]
    pub async fn chunk_text(
        &self,
        Parameters(params): Parameters<ChunkTextParams>,
    ) -> Result<CallToolResult, McpError> {
        // Read input file
        let text = fs::read_to_string(&params.file_path)
            .map_err(|e| McpError::internal_error(format!("Failed to read file: {}", e), None))?;

        tracing::info!(
            file = %params.file_path,
            text_len = text.len(),
            min_size = params.min_size,
            threshold = params.distance_threshold,
            "Running semantic chunker"
        );

        let embedder = create_embedder()?;
        let mut state = ChunkerState::new();
        let mut chunk_ranges: Vec<(usize, usize)> = Vec::new();

        find_chunks_recursive(
            &text,
            0,     // offset
            0,     // depth
            &embedder,
            params.min_size,
            params.delta,
            params.distance_threshold,
            &mut state,
            &mut chunk_ranges,
        )?;

        let chunks: Vec<ChunkSummary> = chunk_ranges
            .iter()
            .enumerate()
            .map(|(i, (start, end))| {
                let chunk_text = &text[*start..*end];
                let preview: String = chunk_text.chars().take(100).collect();
                ChunkSummary {
                    index: i,
                    start: *start,
                    end: *end,
                    size: end - start,
                    preview: if chunk_text.len() > 100 {
                        format!("{}...", preview)
                    } else {
                        preview
                    },
                }
            })
            .collect();

        let sizes: Vec<usize> = chunks.iter().map(|c| c.size).collect();
        let metrics = ChunkMetrics {
            total_chunks: chunks.len(),
            total_embeddings: state.embeddings_computed,
            avg_chunk_size: sizes.iter().sum::<usize>() as f32 / sizes.len().max(1) as f32,
            min_chunk_size: *sizes.iter().min().unwrap_or(&0),
            max_chunk_size: *sizes.iter().max().unwrap_or(&0),
        };

        let result = ChunkResult {
            file: params.file_path.clone(),
            chunks,
            metrics,
        };

        let json = serde_json::to_string_pretty(&result)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        // Write output to same directory as input file
        let input_path = std::path::Path::new(&params.file_path);
        let output_path = input_path
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .join("chunker-output.json");

        fs::write(&output_path, &json)
            .map_err(|e| McpError::internal_error(format!("Failed to write output: {}", e), None))?;

        Ok(CallToolResult::success(vec![rmcp::model::Content::text(
            format!("Chunked {} into {} chunks. Output written to {}",
                params.file_path,
                result.metrics.total_chunks,
                output_path.display()
            )
        )]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunker_simple() {
        // Simple text with clear semantic boundary
        let text = r#"
# Introduction

This is the first section about programming basics.
It covers variables, functions, and control flow.
These are fundamental concepts every developer needs.

# Advanced Topics

This section covers advanced programming patterns.
We discuss design patterns, architecture, and testing.
These concepts build on the fundamentals.
"#;

        let embedder = create_embedder().expect("Failed to create embedder");
        let mut state = ChunkerState::new();
        let mut chunks: Vec<(usize, usize)> = Vec::new();

        let min_size = 50;
        let delta = 30;
        let threshold = 0.2;

        find_chunks_recursive(
            text,
            0,
            0,
            &embedder,
            min_size,
            delta,
            threshold,
            &mut state,
            &mut chunks,
        )
        .expect("Chunking failed");

        println!("Chunks found: {}", chunks.len());
        for (i, (start, end)) in chunks.iter().enumerate() {
            println!("Chunk {}: {} bytes", i, end - start);
            println!("  Preview: {}...", &text[*start..(*start + 50).min(*end)]);
        }

        assert!(!chunks.is_empty(), "Should produce at least one chunk");
    }

    #[test]
    fn test_large_file() {
        let text = std::fs::read_to_string("/Users/esteban/repos/nvim-mcp/docs/designs/001-replayable-explanations.md")
            .expect("Failed to read file");

        println!("File size: {} bytes", text.len());

        let embedder = create_embedder().expect("Failed to create embedder");
        let mut state = ChunkerState::new();
        let mut chunks: Vec<(usize, usize)> = Vec::new();

        let min_size = 100;
        let delta = 50;
        let threshold = 0.2;

        find_chunks_recursive(
            &text,
            0,
            0,
            &embedder,
            min_size,
            delta,
            threshold,
            &mut state,
            &mut chunks,
        )
        .expect("Chunking failed");

        println!("Chunks found: {}", chunks.len());
        println!("Embeddings computed: {}", state.embeddings_computed);
    }

    #[test]
    fn test_find_best_split() {
        let text = r#"
# Part One
This is about cats. Cats are furry animals.
They like to sleep and play with toys.

# Part Two
This is about programming. Code is written in languages.
Developers write software applications.
"#;

        let embedder = create_embedder().expect("Failed to create embedder");
        let mut state = ChunkerState::new();

        let split = find_best_split(text, 20, 30, &embedder, &mut state)
            .expect("Split failed");

        println!("Best split at position: {}", split);
        println!("Left: {}", &text[..split]);
        println!("---");
        println!("Right: {}", &text[split..]);

        // Should split somewhere in the middle
        assert!(split > 20 && split < text.len() - 20);
    }
}
