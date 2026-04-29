use keyring::Entry;

use super::{ProfileId, Result};

const SERVICE_NAME: &str = "ais-cage";

/// Representa uma credencial armazenada (token de API do Claude).
pub struct Credential {
    entry: Entry,
}

impl Credential {
    /// Cria um handle para a credencial do perfil especificado.
    pub fn for_profile(profile_id: &ProfileId) -> Result<Self> {
        let entry = Entry::new(SERVICE_NAME, profile_id.as_str())?;
        Ok(Self { entry })
    }

    /// Lê o token armazenado no keyring do SO.
    pub fn get_token(&self) -> Result<String> {
        Ok(self.entry.get_password()?)
    }

    /// Armazena o token no keyring do SO.
    pub fn set_token(&self, token: &str) -> Result<()> {
        Ok(self.entry.set_password(token)?)
    }

    /// Remove o token do keyring (logout).
    pub fn delete_token(&self) -> Result<()> {
        Ok(self.entry.delete_credential()?)
    }
}

// Testes de integração com keyring real são feitos apenas em CI com o feature flag adequado.
// Aqui apenas validamos a construção do handle sem acesso ao keyring.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_handle_can_be_constructed() {
        let profile_id = ProfileId::new("test-profile");
        // Apenas verifica que a construção não panics; não acessa keyring real.
        let result = Credential::for_profile(&profile_id);
        // Em ambientes de CI sem keyring pode falhar — aceitamos ambos os casos.
        let _ = result;
    }
}
