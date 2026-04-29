pub mod db;
mod metadata;
mod template;

pub use metadata::{Project, ProjectId, ProjectStatus, Stack};
pub use template::{InitTemplate, TemplateField};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProjectError {
    #[error("projeto não encontrado: {0}")]
    NotFound(ProjectId),
    #[error("banco de dados: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialização: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("template inválido: {0}")]
    InvalidTemplate(String),
}

pub type Result<T> = std::result::Result<T, ProjectError>;
