pub mod event;
pub mod widgets;

mod layout;
mod state;

pub use layout::AppLayout;
pub use state::{AppState, Focus, SidebarState};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum UiError {
    #[error("terminal i/o: {0}")]
    Terminal(#[from] std::io::Error),
    #[error("render: {0}")]
    Render(String),
    #[error("canal de eventos encerrado")]
    EventChannelClosed,
}

pub type Result<T> = std::result::Result<T, UiError>;
