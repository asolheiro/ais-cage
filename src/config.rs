use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("parse de configuração: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("serialização: {0}")]
    Serialize(#[from] toml::ser::Error),
}

pub type Result<T> = std::result::Result<T, ConfigError>;

/// Configuração global da aplicação (~/.ais-cage/config.toml).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub docker: DockerConfig,
    pub ui: UiConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DockerConfig {
    /// Imagem Docker usada para os containers de projeto.
    pub image: String,
    /// Comando executado dentro do container.
    pub cmd: Vec<String>,
    /// Caminho dentro do container onde o projeto é montado.
    pub workspace_path: String,
    /// Política de restart do container.
    pub restart_policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    /// Idioma da interface: "pt-BR" ou "en".
    pub language: String,
    /// Número máximo de linhas retidas no buffer PTY.
    pub pty_buffer_lines: usize,
}

impl Default for DockerConfig {
    fn default() -> Self {
        Self {
            image: "ghcr.io/anthropics/claude-code:latest".into(),
            cmd: vec!["claude".into(), "--no-update-notifier".into()],
            workspace_path: "/workspace".into(),
            restart_policy: "on-failure".into(),
        }
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            language: "pt-BR".into(),
            pty_buffer_lines: 10_000,
        }
    }
}

impl AppConfig {
    /// Carrega a configuração do arquivo; usa defaults se não existir.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&raw)?)
    }

    /// Grava a configuração no arquivo, criando diretórios se necessário.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let raw = toml::to_string_pretty(self)?;
        std::fs::write(path, raw)?;
        Ok(())
    }

    /// Caminho padrão do arquivo de configuração no SO atual.
    pub fn default_path() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".ais-cage")
            .join("config.toml")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn default_config_has_expected_image() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.docker.image, "ghcr.io/anthropics/claude-code:latest");
    }

    #[test]
    fn default_config_has_claude_cmd() {
        let cfg = AppConfig::default();
        assert!(cfg.docker.cmd.contains(&"claude".to_string()));
    }

    #[test]
    fn default_config_language_is_pt_br() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.ui.language, "pt-BR");
    }

    #[test]
    fn load_returns_default_when_file_absent() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        let cfg = AppConfig::load(&path).unwrap();
        assert_eq!(cfg.docker.image, AppConfig::default().docker.image);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");

        let mut cfg = AppConfig::default();
        cfg.docker.image = "alpine:latest".into();
        cfg.docker.cmd = vec!["sh".into()];
        cfg.ui.language = "en".into();

        cfg.save(&path).unwrap();
        let loaded = AppConfig::load(&path).unwrap();

        assert_eq!(loaded.docker.image, "alpine:latest");
        assert_eq!(loaded.docker.cmd, vec!["sh"]);
        assert_eq!(loaded.ui.language, "en");
    }

    #[test]
    fn load_partial_toml_fills_missing_with_defaults() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        // Arquivo com apenas uma chave — o resto usa #[serde(default)]
        std::fs::write(&path, "[docker]\nimage = \"myimage:v1\"\n").unwrap();

        let cfg = AppConfig::load(&path).unwrap();
        assert_eq!(cfg.docker.image, "myimage:v1");
        // Campos ausentes devem vir do Default
        assert_eq!(cfg.docker.restart_policy, "on-failure");
        assert_eq!(cfg.ui.language, "pt-BR");
    }

    #[test]
    fn save_creates_parent_directories() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("nested").join("dir").join("config.toml");
        AppConfig::default().save(&path).unwrap();
        assert!(path.exists());
    }
}
