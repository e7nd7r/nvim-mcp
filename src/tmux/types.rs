//! Tmux data types

/// Represents a tmux pane
#[derive(Debug, Clone)]
pub struct Pane {
    pub id: String,
    pub index: usize,
    pub command: String,
    pub is_idle: bool,
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
}

/// Represents a tmux window
#[derive(Debug, Clone)]
pub struct Window {
    pub index: usize,
    pub name: String,
    pub is_active: bool,
}

/// Direction for splitting panes
#[derive(Debug, Clone, Copy)]
pub enum SplitDirection {
    Left,
    Right,
    Up,
    Down,
}

impl SplitDirection {
    pub fn to_tmux_arg(self) -> &'static str {
        match self {
            SplitDirection::Left => "-hb",
            SplitDirection::Right => "-h",
            SplitDirection::Up => "-vb",
            SplitDirection::Down => "-v",
        }
    }
}
