use thiserror::Error;

/// Erros fatais que impedem a inicialização da aplicação.
#[derive(Debug, Error)]
pub enum PreflightError {
    #[error("Docker não encontrado. Instale o Docker Desktop (https://docs.docker.com/get-docker/) e tente novamente.")]
    DockerNotFound,
    #[error("Docker daemon não está respondendo: {0}")]
    DockerNotRunning(String),
    #[error("comando '{0}' não encontrado no PATH. Instale-o e tente novamente.")]
    CommandNotFound(String),
    #[error("versão do Docker insuficiente: encontrada {found}, mínima {minimum}")]
    DockerVersionTooOld { found: String, minimum: String },
    #[error("diretório de dados inacessível: {0}")]
    DataDirInaccessible(String),
}

pub type Result<T> = std::result::Result<T, PreflightError>;

/// Executa todas as verificações de pré-requisitos.
/// Retorna `Ok(())` se tudo está pronto; caso contrário, uma lista de erros.
pub async fn run() -> std::result::Result<(), Vec<PreflightError>> {
    let checks: Vec<std::result::Result<(), PreflightError>> = vec![
        check_docker_binary(),
        check_data_dir(),
        check_docker_daemon().await,
    ];

    let errors: Vec<PreflightError> = checks.into_iter().filter_map(|r| r.err()).collect();

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Verifica se o binário `docker` está no PATH.
pub fn check_docker_binary() -> Result<()> {
    which_command("docker").map_err(|_| PreflightError::DockerNotFound)
}

/// Verifica se o diretório de dados (~/.ais-cage) pode ser criado/acessado.
pub fn check_data_dir() -> Result<()> {
    let data_dir = dirs::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".ais-cage");

    std::fs::create_dir_all(&data_dir)
        .map_err(|e| PreflightError::DataDirInaccessible(e.to_string()))
}

/// Verifica se o daemon Docker está respondendo via `docker info`.
pub async fn check_docker_daemon() -> Result<()> {
    let output = tokio::process::Command::new("docker")
        .args(["info", "--format", "{{.ServerVersion}}"])
        .output()
        .await
        .map_err(|_| PreflightError::DockerNotFound)?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(PreflightError::DockerNotRunning(stderr));
    }

    Ok(())
}

/// Verifica se um comando está disponível no PATH (portável entre SOs).
fn which_command(cmd: &str) -> std::result::Result<(), ()> {
    // Usa `where` no Windows e `which` em Unix
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("where").arg(cmd).output();
    #[cfg(not(target_os = "windows"))]
    let result = std::process::Command::new("which").arg(cmd).output();

    match result {
        Ok(out) if out.status.success() => Ok(()),
        _ => Err(()),
    }
}

/// Formata os erros de preflight em uma mensagem amigável para exibição no terminal.
pub fn format_errors(errors: &[PreflightError]) -> String {
    let mut msg = String::from("AIs-Cage não pôde iniciar. Problemas encontrados:\n\n");
    for (i, e) in errors.iter().enumerate() {
        msg.push_str(&format!("  {}. {}\n", i + 1, e));
    }
    msg.push_str("\nResolva os problemas acima e tente novamente.");
    msg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_docker_binary_finds_or_fails_gracefully() {
        // Em CI sem Docker, retorna Err; em máquinas de dev, retorna Ok.
        // O teste só verifica que não há panic.
        let _ = check_docker_binary();
    }

    #[test]
    fn check_data_dir_creates_directory() {
        // Deve conseguir criar ~/.ais-cage (ou já existe)
        assert!(check_data_dir().is_ok());
    }

    #[test]
    fn format_errors_includes_all_messages() {
        let errors = vec![
            PreflightError::DockerNotFound,
            PreflightError::DataDirInaccessible("permissão negada".into()),
        ];
        let msg = format_errors(&errors);
        assert!(msg.contains("Docker não encontrado"));
        assert!(msg.contains("permissão negada"));
        assert!(msg.contains("1."));
        assert!(msg.contains("2."));
    }

    #[test]
    fn format_errors_single_error() {
        let errors = vec![PreflightError::DockerNotFound];
        let msg = format_errors(&errors);
        assert!(msg.contains("1."));
        assert!(!msg.contains("2."));
    }

    #[tokio::test]
    async fn check_docker_daemon_returns_result_without_panic() {
        // Só verifica que não há panic; resultado depende do ambiente.
        let _ = check_docker_daemon().await;
    }
}
