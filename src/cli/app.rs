//! Application context - holds config and provides handler methods

use color_eyre::eyre::Result;

use crate::config::Config;

/// Main application context
pub struct App {
    pub config: Config,
}

impl App {
    /// Create a new App with loaded config
    pub fn new() -> Result<Self> {
        let config = Config::load()?;
        Ok(Self { config })
    }
}
