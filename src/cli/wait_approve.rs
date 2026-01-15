//! Wait-approve handler - waits for user approval after command execution
//!
//! Reads command output from stdin, displays it, then waits for approval via:
//! - IPC socket triggered by tmux keybindings (prefix+y/n)
//! - Typed input (yes/no or y/n)

use color_eyre::eyre::{eyre, Result};
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use tokio::fs::File;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;

use super::App;
use crate::ipc::{self, HookResponse, Message};
use crate::tmux::TmuxClient;

impl App {
    /// Wait for approval - reads stdin, displays, waits for typed input or IPC
    pub async fn run_wait_approve(&self, command: Option<String>, hook_socket: Option<PathBuf>) -> Result<()> {
        // Read all input from stdin (command output) - use spawn_blocking for sync IO
        let output = tokio::task::spawn_blocking(|| {
            let mut output = String::new();
            io::stdin().read_to_string(&mut output).map(|_| output)
        })
        .await??;

        // Display the output
        print!("{}", output);
        io::stdout().flush()?;

        // Set up IPC server for keybindings
        let socket_path = ipc::socket_path();
        let listener = self.setup_async_ipc_listener(&socket_path).await?;

        // Set up keybindings if in tmux
        if TmuxClient::is_inside_tmux() {
            if let Ok(tmux) = TmuxClient::new() {
                self.setup_approval_keybindings(&tmux, &socket_path)?;
            }
        }

        // Show prompt
        let cmd_display = command.as_deref().unwrap_or("command");
        print!(
            "\n\x1b[1;34m━━━ {} completed | yes/no: \x1b[0m",
            cmd_display,
        );
        io::stdout().flush()?;

        // Wait for typed input or IPC message
        let msg = self.async_wait_for_input(&listener).await?;

        // Clean up socket
        let _ = std::fs::remove_file(&socket_path);

        // Send response back to hook if hook_socket is provided
        if let Some(hook_sock) = hook_socket {
            let response = match msg {
                Message::Approve => {
                    println!("\x1b[1;32m✓ Sending to Claude\x1b[0m");
                    HookResponse::Approved { output }
                }
                Message::Deny | Message::Ping => {
                    println!("\x1b[1;33m✗ Skipped\x1b[0m");
                    HookResponse::Denied
                }
            };

            // Send response to hook via IPC
            let mut stream = UnixStream::connect(&hook_sock)?;
            let json = serde_json::to_string(&response)?;
            writeln!(stream, "{}", json)?;
        } else {
            // Legacy mode: output to stderr
            match msg {
                Message::Approve => {
                    println!("\x1b[1;32m✓ Sending to Claude\x1b[0m");
                    eprintln!("[nvim-mcp] Command output:");
                    if let Some(cmd) = command {
                        eprintln!("$ {}", cmd);
                    }
                    eprintln!("---OUTPUT---");
                    eprint!("{}", output);
                    eprintln!("---END OUTPUT---");
                }
                Message::Deny | Message::Ping => {
                    println!("\x1b[1;33m✗ Skipped\x1b[0m");
                    eprintln!("[nvim-mcp] User skipped sending output");
                }
            }
        }

        Ok(())
    }

    /// Set up async IPC listener
    async fn setup_async_ipc_listener(&self, socket_path: &std::path::Path) -> Result<UnixListener> {
        // Remove existing socket if present
        if socket_path.exists() {
            std::fs::remove_file(socket_path)?;
        }

        // Ensure parent directory exists
        if let Some(parent) = socket_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let listener = UnixListener::bind(socket_path)?;
        Ok(listener)
    }

    /// Wait for typed input (yes/no) or IPC message using tokio::select
    async fn async_wait_for_input(&self, listener: &UnixListener) -> Result<Message> {
        // Open /dev/tty for keyboard input
        let tty = File::open("/dev/tty").await?;
        let mut tty_reader = BufReader::new(tty);
        let mut line = String::new();

        loop {
            tokio::select! {
                // Wait for keyboard input from /dev/tty
                result = tty_reader.read_line(&mut line) => {
                    match result {
                        Ok(0) => return Err(eyre!("EOF on tty")),
                        Ok(_) => {
                            let input = line.trim().to_lowercase();
                            match input.as_str() {
                                "y" | "yes" => return Ok(Message::Approve),
                                "n" | "no" => return Ok(Message::Deny),
                                _ => {
                                    // Invalid input, clear and continue
                                    line.clear();
                                    print!("\x1b[1;31mInvalid input. yes/no: \x1b[0m");
                                    io::stdout().flush()?;
                                }
                            }
                        }
                        Err(e) => return Err(e.into()),
                    }
                }

                // Wait for IPC connection
                result = listener.accept() => {
                    match result {
                        Ok((mut stream, _)) => {
                            let mut reader = BufReader::new(&mut stream);
                            let mut ipc_line = String::new();
                            if reader.read_line(&mut ipc_line).await.is_ok() {
                                if let Ok(msg) = serde_json::from_str::<Message>(ipc_line.trim()) {
                                    // Send acknowledgment
                                    let _ = stream.write_all(b"{\"status\":\"ok\"}\n").await;
                                    return Ok(msg);
                                }
                            }
                        }
                        Err(_) => continue,
                    }
                }
            }
        }
    }

    /// Set up tmux keybindings for approval (prefix+key)
    fn setup_approval_keybindings(
        &self,
        tmux: &TmuxClient,
        socket_path: &std::path::Path,
    ) -> Result<()> {
        let socket_str = socket_path.display();
        let bin = std::env::current_exe()?.display().to_string();

        let approve_cmd = format!("{} send --socket '{}' approve", bin, socket_str);
        let deny_cmd = format!("{} send --socket '{}' deny", bin, socket_str);

        // Prefix keybindings (prefix+y, prefix+n)
        let _ = tmux.bind_key(&self.config.hook.send_key, &approve_cmd);
        let _ = tmux.bind_key(&self.config.hook.skip_key, &deny_cmd);

        Ok(())
    }
}
