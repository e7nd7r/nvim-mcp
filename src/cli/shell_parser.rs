//! Shell command parser for extracting command names from complex shell strings
//!
//! Handles: pipes (|), AND (&&), OR (||), semicolons (;), and quoted strings

/// Extract all command invocations from a shell command string
/// Returns a list of command strings (command + subcommands, without flags/args)
///
/// Examples:
/// - `pass` -> ["pass"]
/// - `echo "hi" | pass show` -> ["echo", "pass show"]
/// - `git commit -m "pass"` -> ["git commit"]
/// - `docker compose up -d` -> ["docker compose up"]
pub fn extract_commands(input: &str) -> Vec<String> {
    let segments = split_on_operators(input);
    segments
        .into_iter()
        .filter_map(|seg| extract_command_from_segment(&seg))
        .collect()
}

/// Split command string on shell operators (|, &&, ||, ;) while respecting quotes
fn split_on_operators(input: &str) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut chars = input.chars().peekable();
    let mut in_single_quote = false;
    let mut in_double_quote = false;

    while let Some(c) = chars.next() {
        // Handle quotes
        if c == '\'' && !in_double_quote {
            in_single_quote = !in_single_quote;
            current.push(c);
            continue;
        }
        if c == '"' && !in_single_quote {
            in_double_quote = !in_double_quote;
            current.push(c);
            continue;
        }

        // If inside quotes, just append
        if in_single_quote || in_double_quote {
            current.push(c);
            continue;
        }

        // Check for operators
        match c {
            '|' => {
                // Check for || vs |
                if chars.peek() == Some(&'|') {
                    chars.next(); // consume second |
                }
                if !current.trim().is_empty() {
                    segments.push(current.trim().to_string());
                }
                current = String::new();
            }
            '&' => {
                if chars.peek() == Some(&'&') {
                    chars.next(); // consume second &
                    if !current.trim().is_empty() {
                        segments.push(current.trim().to_string());
                    }
                    current = String::new();
                } else {
                    // Background operator, just append
                    current.push(c);
                }
            }
            ';' => {
                if !current.trim().is_empty() {
                    segments.push(current.trim().to_string());
                }
                current = String::new();
            }
            _ => {
                current.push(c);
            }
        }
    }

    // Don't forget the last segment
    if !current.trim().is_empty() {
        segments.push(current.trim().to_string());
    }

    segments
}

/// Extract command name (with subcommands) from a single command segment
/// Stops at flags (starting with -) or quoted arguments
fn extract_command_from_segment(segment: &str) -> Option<String> {
    let mut parts = Vec::new();
    let mut chars = segment.chars().peekable();
    let mut current_word = String::new();
    let mut in_single_quote = false;
    let mut in_double_quote = false;

    while let Some(c) = chars.next() {
        // Handle quotes
        if c == '\'' && !in_double_quote {
            in_single_quote = !in_single_quote;
            // If we hit a quote, this is an argument, stop collecting command parts
            if !current_word.is_empty() {
                parts.push(current_word.clone());
                current_word.clear();
            }
            // Skip the rest - it's arguments
            break;
        }
        if c == '"' && !in_single_quote {
            in_double_quote = !in_double_quote;
            if !current_word.is_empty() {
                parts.push(current_word.clone());
                current_word.clear();
            }
            break;
        }

        if in_single_quote || in_double_quote {
            continue;
        }

        if c.is_whitespace() {
            if !current_word.is_empty() {
                // Check if this word is a flag
                if current_word.starts_with('-') {
                    // Stop - everything from here is arguments
                    break;
                }
                parts.push(current_word.clone());
                current_word.clear();
            }
        } else {
            current_word.push(c);
        }
    }

    // Handle last word if not a flag
    if !current_word.is_empty() && !current_word.starts_with('-') {
        parts.push(current_word);
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_command() {
        assert_eq!(extract_commands("pass"), vec!["pass"]);
        assert_eq!(extract_commands("ls -la"), vec!["ls"]);
        assert_eq!(extract_commands("printenv HOME"), vec!["printenv HOME"]);
    }

    #[test]
    fn test_command_with_subcommands() {
        assert_eq!(extract_commands("docker compose up"), vec!["docker compose up"]);
        assert_eq!(extract_commands("docker compose up -d"), vec!["docker compose up"]);
        assert_eq!(extract_commands("git commit -m 'msg'"), vec!["git commit"]);
    }

    #[test]
    fn test_piped_commands() {
        assert_eq!(
            extract_commands("echo hi | pass"),
            vec!["echo hi", "pass"]
        );
        assert_eq!(
            extract_commands("cat file | grep pattern | wc -l"),
            vec!["cat file", "grep pattern", "wc"]
        );
    }

    #[test]
    fn test_and_or_operators() {
        assert_eq!(
            extract_commands("test && pass"),
            vec!["test", "pass"]
        );
        assert_eq!(
            extract_commands("cmd1 || cmd2 && cmd3"),
            vec!["cmd1", "cmd2", "cmd3"]
        );
    }

    #[test]
    fn test_semicolon() {
        assert_eq!(
            extract_commands("echo hi; pass; ls"),
            vec!["echo hi", "pass", "ls"]
        );
    }

    #[test]
    fn test_quoted_args_not_matched() {
        // "pass" inside quotes should not be extracted as a command
        assert_eq!(
            extract_commands("git commit -m \"mentions pass\""),
            vec!["git commit"]
        );
        assert_eq!(
            extract_commands("echo 'pass' | cat"),
            vec!["echo", "cat"]
        );
    }

    #[test]
    fn test_complex_command() {
        assert_eq!(
            extract_commands("npm run build && docker compose up -d || echo 'failed'"),
            vec!["npm run build", "docker compose up", "echo"]
        );
    }
}
