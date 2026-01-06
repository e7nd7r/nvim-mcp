//! Neovim RPC client with auto-reconnect support.
//!
//! Connects to Neovim via msgpack-rpc over Unix socket.
//! Automatically attempts to reconnect on each operation if disconnected.

use color_eyre::{eyre::Context, Result};
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tracing::{debug, info, warn};

/// Neovim RPC client that auto-reconnects on each call.
pub struct NvimClient {
    socket_path: PathBuf,
    stream: Option<UnixStream>,
    msgid: u32,
}

impl NvimClient {
    /// Create a new client targeting the given socket path.
    /// Does not connect immediately - connection happens on first use.
    pub fn new(socket_path: PathBuf) -> Self {
        Self {
            socket_path,
            stream: None,
            msgid: 0,
        }
    }

    /// Get the default socket path for the current directory.
    pub fn default_socket_path() -> PathBuf {
        std::env::var("NVIM_LISTEN_ADDRESS")
            .or_else(|_| std::env::var("NVIM"))
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                cwd.join(".nvim").join("nvim.sock")
            })
    }

    /// Ensure we have an active connection, reconnecting if necessary.
    fn ensure_connected(&mut self) -> Result<()> {
        // If no stream, try to connect
        if self.stream.is_none() {
            self.connect()?;
        }
        Ok(())
    }

    /// Attempt to connect to the Neovim socket.
    fn connect(&mut self) -> Result<()> {
        debug!(path = %self.socket_path.display(), "Connecting to nvim socket");

        let stream = UnixStream::connect(&self.socket_path).with_context(|| {
            format!(
                "Failed to connect to nvim socket: {}",
                self.socket_path.display()
            )
        })?;

        info!(path = %self.socket_path.display(), "Connected to nvim");
        self.stream = Some(stream);
        self.msgid = 0;
        Ok(())
    }

    /// Execute an RPC call, reconnecting if necessary.
    fn call(&mut self, method: &str, args: Vec<rmpv::Value>) -> Result<rmpv::Value> {
        // Try to ensure connection
        if let Err(e) = self.ensure_connected() {
            // Clear any stale connection
            self.stream = None;
            return Err(e);
        }

        // Try the call, and if it fails, try once more after reconnecting
        match self.call_inner(method, args.clone()) {
            Ok(result) => Ok(result),
            Err(e) => {
                warn!(error = %e, "RPC call failed, attempting reconnect");
                self.stream = None;
                self.connect()?;
                self.call_inner(method, args)
            }
        }
    }

    /// Internal RPC call implementation.
    fn call_inner(&mut self, method: &str, args: Vec<rmpv::Value>) -> Result<rmpv::Value> {
        let stream = self
            .stream
            .as_mut()
            .ok_or_else(|| color_eyre::eyre::eyre!("Not connected to nvim"))?;

        self.msgid += 1;
        let msgid = self.msgid;

        // msgpack-rpc request: [type=0, msgid, method, args]
        let request = rmpv::Value::Array(vec![
            rmpv::Value::Integer(0.into()), // type: request
            rmpv::Value::Integer(msgid.into()),
            rmpv::Value::String(method.into()),
            rmpv::Value::Array(args),
        ]);

        // Serialize and send
        let mut buf = Vec::new();
        rmpv::encode::write_value(&mut buf, &request)?;
        stream.write_all(&buf)?;
        stream.flush()?;

        // Read response
        let response = rmpv::decode::read_value(&mut stream.try_clone()?)?;

        // Parse response: [type=1, msgid, error, result]
        if let rmpv::Value::Array(parts) = response {
            if parts.len() >= 4 {
                let err = &parts[2];
                let result = &parts[3];

                if !err.is_nil() {
                    color_eyre::eyre::bail!("Nvim RPC error: {:?}", err);
                }

                return Ok(result.clone());
            }
        }

        color_eyre::eyre::bail!("Invalid nvim RPC response")
    }

    /// Execute Lua code in Neovim.
    pub fn execute_lua(&mut self, code: &str) -> Result<rmpv::Value> {
        self.call(
            "nvim_exec_lua",
            vec![
                rmpv::Value::String(code.into()),
                rmpv::Value::Array(vec![]), // empty args
            ],
        )
    }

    /// Execute a Vim command.
    pub fn command(&mut self, command: &str) -> Result<()> {
        self.call("nvim_command", vec![rmpv::Value::String(command.into())])?;
        Ok(())
    }

    /// Evaluate a Vimscript expression.
    pub fn eval(&mut self, expr: &str) -> Result<rmpv::Value> {
        self.call("nvim_eval", vec![rmpv::Value::String(expr.into())])
    }

    /// Get current buffer info (buffer number, file path, first 100 lines).
    pub fn get_current_buffer(&mut self) -> Result<String> {
        let lua_code = r#"
            local buf = vim.api.nvim_get_current_buf()
            local name = vim.api.nvim_buf_get_name(buf)
            local lines = vim.api.nvim_buf_get_lines(buf, 0, 100, false)
            return vim.json.encode({
                buffer = buf,
                file = name,
                lines = lines
            })
        "#;
        let result = self.execute_lua(lua_code)?;
        Ok(format!("{:?}", result))
    }
}

// ============================================================================
// Connection Status
// ============================================================================

/// Status information about the nvim connection.
#[derive(Debug, Clone)]
pub struct ConnectionStatus {
    /// Path to the socket we're targeting.
    pub socket_path: String,
    /// Whether we currently have an active connection.
    pub connected: bool,
}

// ============================================================================
// Shared Client
// ============================================================================

/// Thread-safe wrapper around NvimClient.
#[derive(Clone)]
pub struct SharedNvimClient {
    inner: Arc<Mutex<NvimClient>>,
}

impl SharedNvimClient {
    /// Create a new shared client.
    pub fn new(socket_path: PathBuf) -> Self {
        Self {
            inner: Arc::new(Mutex::new(NvimClient::new(socket_path))),
        }
    }

    /// Create with the default socket path.
    pub fn with_default_path() -> Self {
        Self::new(NvimClient::default_socket_path())
    }

    /// Get the current connection status.
    pub fn status(&self) -> ConnectionStatus {
        let guard = self.inner.lock().unwrap();
        ConnectionStatus {
            socket_path: guard.socket_path.to_string_lossy().to_string(),
            connected: guard.stream.is_some(),
        }
    }

    /// Swap to a different nvim socket.
    /// Disconnects from current instance and targets the new socket path.
    pub fn swap(&self, socket_path: &str) -> Result<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|e| color_eyre::eyre::eyre!("Lock error: {}", e))?;

        // Disconnect from current
        guard.stream = None;

        // Set new socket path
        guard.socket_path = PathBuf::from(socket_path);

        // Try to connect to the new socket
        guard.connect()?;

        info!(path = %socket_path, "Swapped to new nvim instance");
        Ok(())
    }

    /// Execute Lua code.
    pub fn execute_lua(&self, code: &str) -> Result<rmpv::Value> {
        self.inner
            .lock()
            .map_err(|e| color_eyre::eyre::eyre!("Lock error: {}", e))?
            .execute_lua(code)
    }

    /// Execute a Vim command.
    pub fn command(&self, command: &str) -> Result<()> {
        self.inner
            .lock()
            .map_err(|e| color_eyre::eyre::eyre!("Lock error: {}", e))?
            .command(command)
    }

    /// Evaluate a Vimscript expression.
    pub fn eval(&self, expr: &str) -> Result<rmpv::Value> {
        self.inner
            .lock()
            .map_err(|e| color_eyre::eyre::eyre!("Lock error: {}", e))?
            .eval(expr)
    }

    /// Get current buffer info.
    pub fn get_current_buffer(&self) -> Result<String> {
        self.inner
            .lock()
            .map_err(|e| color_eyre::eyre::eyre!("Lock error: {}", e))?
            .get_current_buffer()
    }
}
