use std::path::PathBuf;

use super::{Result, RuntimeError};

/// Referência a uma imagem Docker no formato `name:tag`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRef {
    name: String,
    tag: String,
}

impl ImageRef {
    /// Imagem oficial do Claude Code CLI.
    pub fn claude_code() -> Self {
        Self {
            name: "ghcr.io/anthropics/claude-code".into(),
            tag: "latest".into(),
        }
    }

    pub fn custom(name: impl Into<String>, tag: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            tag: tag.into(),
        }
    }

    /// Retorna a string completa `name:tag` usada pela Docker API.
    pub fn full(&self) -> String {
        format!("{}:{}", self.name, self.tag)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Parseia uma string `name:tag` ou `name`; usa `latest` como tag fallback.
    /// Em caso de string inválida, retorna a imagem padrão do Claude Code.
    pub fn from_str_lossy(s: &str) -> Self {
        use std::str::FromStr;
        Self::from_str(s).unwrap_or_else(|_| Self::claude_code())
    }
}

impl std::fmt::Display for ImageRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.full())
    }
}

impl std::str::FromStr for ImageRef {
    type Err = RuntimeError;

    fn from_str(s: &str) -> Result<Self> {
        match s.splitn(2, ':').collect::<Vec<_>>().as_slice() {
            [name, tag] if !name.is_empty() && !tag.is_empty() => Ok(Self {
                name: (*name).to_string(),
                tag: (*tag).to_string(),
            }),
            [name] if !name.is_empty() => Ok(Self {
                name: (*name).to_string(),
                tag: "latest".into(),
            }),
            _ => Err(RuntimeError::InvalidImage(s.to_string())),
        }
    }
}

/// Um bind-mount entre um diretório do host e um caminho dentro do container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeMount {
    /// Caminho absoluto no host.
    pub host_path: PathBuf,
    /// Caminho absoluto dentro do container.
    pub container_path: PathBuf,
    pub read_only: bool,
}

impl VolumeMount {
    pub fn new(host_path: impl Into<PathBuf>, container_path: impl Into<PathBuf>) -> Self {
        Self {
            host_path: host_path.into(),
            container_path: container_path.into(),
            read_only: false,
        }
    }

    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self
    }

    /// Formato `host:container[:ro]` aceito pela Docker API.
    pub fn to_bind_string(&self) -> String {
        let suffix = if self.read_only { ":ro" } else { "" };
        format!(
            "{}:{}{}",
            self.host_path.display(),
            self.container_path.display(),
            suffix
        )
    }
}

/// Configuração completa para subir um container de projeto.
#[derive(Debug, Clone)]
pub struct ContainerConfig {
    pub image: ImageRef,
    pub name: String,
    pub mounts: Vec<VolumeMount>,
    pub env: Vec<(String, String)>,
    /// Comando a executar dentro do container (substitui o CMD da imagem).
    pub cmd: Option<Vec<String>>,
    /// Política de restart: "no" | "always" | "on-failure"
    pub restart_policy: String,
}

impl ContainerConfig {
    pub fn new(name: impl Into<String>, image: ImageRef) -> Self {
        Self {
            image,
            name: name.into(),
            mounts: Vec::new(),
            env: Vec::new(),
            cmd: None,
            restart_policy: "on-failure".into(),
        }
    }

    pub fn with_mount(mut self, mount: VolumeMount) -> Self {
        self.mounts.push(mount);
        self
    }

    pub fn with_env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    pub fn with_cmd(mut self, cmd: Vec<String>) -> Self {
        self.cmd = Some(cmd);
        self
    }

    /// Serializa as variáveis de ambiente no formato `KEY=VALUE` para a Docker API.
    pub fn env_strings(&self) -> Vec<String> {
        self.env.iter().map(|(k, v)| format!("{k}={v}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn image_ref_claude_code_format() {
        let img = ImageRef::claude_code();
        assert_eq!(img.full(), "ghcr.io/anthropics/claude-code:latest");
    }

    #[test]
    fn image_ref_parse_with_tag() {
        let img = ImageRef::from_str("ubuntu:22.04").unwrap();
        assert_eq!(img.name(), "ubuntu");
        assert_eq!(img.tag(), "22.04");
        assert_eq!(img.full(), "ubuntu:22.04");
    }

    #[test]
    fn image_ref_parse_without_tag_defaults_to_latest() {
        let img = ImageRef::from_str("ubuntu").unwrap();
        assert_eq!(img.tag(), "latest");
    }

    #[test]
    fn image_ref_parse_empty_is_error() {
        assert!(ImageRef::from_str("").is_err());
    }

    #[test]
    fn image_ref_display() {
        let img = ImageRef::custom("myrepo/myapp", "v1.2.3");
        assert_eq!(img.to_string(), "myrepo/myapp:v1.2.3");
    }

    #[test]
    fn volume_mount_bind_string_rw() {
        let m = VolumeMount::new("/tmp/project", "/workspace");
        assert_eq!(m.to_bind_string(), "/tmp/project:/workspace");
    }

    #[test]
    fn volume_mount_bind_string_ro() {
        let m = VolumeMount::new("/tmp/project", "/workspace").read_only();
        assert_eq!(m.to_bind_string(), "/tmp/project:/workspace:ro");
    }

    #[test]
    fn container_config_env_strings() {
        let cfg = ContainerConfig::new("test", ImageRef::claude_code())
            .with_env("ANTHROPIC_API_KEY", "sk-test")
            .with_env("LANG", "pt_BR.UTF-8");

        let env = cfg.env_strings();
        assert_eq!(env.len(), 2);
        assert!(env.contains(&"ANTHROPIC_API_KEY=sk-test".to_string()));
        assert!(env.contains(&"LANG=pt_BR.UTF-8".to_string()));
    }

    #[test]
    fn container_config_builder_chain() {
        let mount = VolumeMount::new("/tmp/p", "/workspace");
        let cfg = ContainerConfig::new("meu-container", ImageRef::claude_code())
            .with_mount(mount.clone())
            .with_env("FOO", "bar");

        assert_eq!(cfg.name, "meu-container");
        assert_eq!(cfg.mounts.len(), 1);
        assert_eq!(cfg.env.len(), 1);
        assert_eq!(cfg.restart_policy, "on-failure");
    }

    #[test]
    fn container_config_with_cmd() {
        let cfg = ContainerConfig::new("c", ImageRef::claude_code())
            .with_cmd(vec!["claude".into(), "--no-update-notifier".into()]);

        assert_eq!(cfg.cmd.unwrap(), vec!["claude", "--no-update-notifier"]);
    }
}
