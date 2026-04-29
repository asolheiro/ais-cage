mod config;
mod manager;

pub use config::{ContainerConfig, ImageRef, VolumeMount};
pub use manager::ContainerManager;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("docker: {0}")]
    Docker(#[from] bollard::errors::Error),
    #[error("container não encontrado: {0}")]
    ContainerNotFound(ContainerId),
    #[error("imagem inválida: {0}")]
    InvalidImage(String),
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("timeout aguardando container ficar pronto")]
    StartupTimeout,
}

pub type Result<T> = std::result::Result<T, RuntimeError>;

/// Identificador opaco de um container Docker em execução.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContainerId(String);

impl ContainerId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ContainerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
