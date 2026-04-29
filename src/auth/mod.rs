mod credentials;
mod profile;

pub use credentials::Credential;
pub use profile::{Profile, ProfileId};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("perfil não encontrado: {0}")]
    ProfileNotFound(ProfileId),
    #[error("keyring: {0}")]
    Keyring(#[from] keyring::Error),
    #[error("perfil inválido: {0}")]
    InvalidProfile(String),
}

pub type Result<T> = std::result::Result<T, AuthError>;
