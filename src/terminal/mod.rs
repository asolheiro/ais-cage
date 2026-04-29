mod pty;
mod session;

pub use pty::PtySize;
pub use session::{PtySession, SessionEvent};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TerminalError {
    #[error("pty: {0}")]
    Pty(String),
    #[error("processo encerrado com código {0}")]
    ProcessExited(u32),
    #[error("sessão já encerrada")]
    SessionClosed,
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, TerminalError>;
