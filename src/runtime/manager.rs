use bollard::{
    container::{
        CreateContainerOptions, ListContainersOptions, RemoveContainerOptions,
        StartContainerOptions, StopContainerOptions,
    },
    image::CreateImageOptions,
    models::{
        ContainerStateStatusEnum, HostConfig, Mount, MountTypeEnum, RestartPolicy,
        RestartPolicyNameEnum,
    },
    Docker,
};
use futures_util::StreamExt;
use std::collections::HashMap;
use tracing::{debug, info};

use super::{config::ContainerConfig, ContainerId, Result, RuntimeError};

/// Estado observável de um container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerState {
    Running,
    Exited(i64),
    Paused,
    Unknown,
}

/// Gerencia o ciclo de vida de containers Docker para os projetos do AIs-Cage.
pub struct ContainerManager {
    docker: Docker,
}

impl ContainerManager {
    /// Conecta ao daemon Docker usando o socket padrão do SO.
    pub fn connect() -> Result<Self> {
        let docker = Docker::connect_with_local_defaults()?;
        Ok(Self { docker })
    }

    /// Faz pull da imagem se ela ainda não estiver disponível localmente.
    pub async fn ensure_image(&self, image: &str) -> Result<()> {
        info!(image, "verificando imagem local");

        let options = CreateImageOptions {
            from_image: image,
            ..Default::default()
        };

        let mut stream = self.docker.create_image(Some(options), None, None);
        while let Some(event) = stream.next().await {
            match event {
                Ok(info) => debug!(?info, "pull progress"),
                Err(e) => return Err(RuntimeError::Docker(e)),
            }
        }

        info!(image, "imagem pronta");
        Ok(())
    }

    /// Cria e inicia um container a partir de uma `ContainerConfig`.
    /// Retorna o `ContainerId` do container criado.
    pub async fn start(&self, cfg: &ContainerConfig) -> Result<ContainerId> {
        info!(name = %cfg.name, image = %cfg.image, "criando container");

        let mounts: Vec<Mount> = cfg
            .mounts
            .iter()
            .map(|m| Mount {
                target: Some(m.container_path.to_string_lossy().into_owned()),
                source: Some(m.host_path.to_string_lossy().into_owned()),
                typ: Some(MountTypeEnum::BIND),
                read_only: Some(m.read_only),
                ..Default::default()
            })
            .collect();

        let restart_policy_name = match cfg.restart_policy.as_str() {
            "always" => RestartPolicyNameEnum::ALWAYS,
            "on-failure" => RestartPolicyNameEnum::ON_FAILURE,
            _ => RestartPolicyNameEnum::NO,
        };

        let host_config = HostConfig {
            mounts: Some(mounts),
            restart_policy: Some(RestartPolicy {
                name: Some(restart_policy_name),
                maximum_retry_count: Some(3),
            }),
            ..Default::default()
        };

        let env_strings = cfg.env_strings();

        let cmd = cfg.cmd.clone();

        let config = bollard::container::Config {
            image: Some(cfg.image.full()),
            env: Some(env_strings),
            cmd,
            host_config: Some(host_config),
            tty: Some(true),
            open_stdin: Some(true),
            attach_stdin: Some(true),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            ..Default::default()
        };

        let options = CreateContainerOptions {
            name: cfg.name.clone(),
            platform: None,
        };

        let response = self.docker.create_container(Some(options), config).await?;

        let id = ContainerId::new(response.id);
        info!(container_id = %id, "container criado, iniciando");

        self.docker
            .start_container(id.as_str(), None::<StartContainerOptions<String>>)
            .await?;

        info!(container_id = %id, "container em execução");
        Ok(id)
    }

    /// Para o container graciosamente (SIGTERM + timeout de 10s).
    pub async fn stop(&self, id: &ContainerId) -> Result<()> {
        info!(container_id = %id, "parando container");

        let options = StopContainerOptions { t: 10 };
        self.docker
            .stop_container(id.as_str(), Some(options))
            .await?;

        info!(container_id = %id, "container parado");
        Ok(())
    }

    /// Para e remove o container (usado ao arquivar/deletar um projeto).
    pub async fn remove(&self, id: &ContainerId, force: bool) -> Result<()> {
        info!(container_id = %id, force, "removendo container");

        let options = RemoveContainerOptions {
            force,
            ..Default::default()
        };
        self.docker
            .remove_container(id.as_str(), Some(options))
            .await?;

        info!(container_id = %id, "container removido");
        Ok(())
    }

    /// Retorna o estado atual de um container pelo ID.
    pub async fn state(&self, id: &ContainerId) -> Result<ContainerState> {
        let info = self
            .docker
            .inspect_container(id.as_str(), None)
            .await
            .map_err(|e| match e {
                bollard::errors::Error::DockerResponseServerError {
                    status_code: 404, ..
                } => RuntimeError::ContainerNotFound(id.clone()),
                other => RuntimeError::Docker(other),
            })?;

        // Extrai exit_code antes de consumir info.state
        let exit_code = info.state.as_ref().and_then(|s| s.exit_code).unwrap_or(0);

        let state = info
            .state
            .and_then(|s| s.status)
            .map(|status| match status {
                ContainerStateStatusEnum::RUNNING => ContainerState::Running,
                ContainerStateStatusEnum::PAUSED => ContainerState::Paused,
                ContainerStateStatusEnum::EXITED => ContainerState::Exited(exit_code),
                _ => ContainerState::Unknown,
            })
            .unwrap_or(ContainerState::Unknown);

        Ok(state)
    }

    /// Lista os IDs de containers cujo nome começa com o prefixo dado.
    pub async fn list_by_prefix(&self, prefix: &str) -> Result<Vec<ContainerId>> {
        let mut filters = HashMap::new();
        filters.insert("name", vec![prefix]);

        let options = ListContainersOptions {
            all: true,
            filters,
            ..Default::default()
        };

        let containers = self.docker.list_containers(Some(options)).await?;

        let ids = containers
            .into_iter()
            .filter_map(|c| c.id)
            .map(ContainerId::new)
            .collect();

        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::config::{ContainerConfig, ImageRef};

    #[test]
    fn container_state_eq() {
        assert_eq!(ContainerState::Running, ContainerState::Running);
        assert_ne!(ContainerState::Running, ContainerState::Paused);
        assert_eq!(ContainerState::Exited(0), ContainerState::Exited(0));
        assert_ne!(ContainerState::Exited(0), ContainerState::Exited(1));
    }

    #[test]
    fn container_id_display() {
        let id = ContainerId::new("abc123");
        assert_eq!(id.to_string(), "abc123");
        assert_eq!(id.as_str(), "abc123");
    }

    #[test]
    fn connect_does_not_panic() {
        // Apenas verifica que a construção não panic; o daemon pode não estar rodando.
        let _ = ContainerManager::connect();
    }

    #[tokio::test]
    #[ignore = "requer Docker daemon"]
    async fn integration_pull_and_run_hello_world() {
        let mgr = ContainerManager::connect().expect("daemon não encontrado");

        mgr.ensure_image("hello-world:latest")
            .await
            .expect("pull falhou");

        let cfg = ContainerConfig::new(
            "ais-cage-test-hw",
            ImageRef::custom("hello-world", "latest"),
        )
        .with_env("TEST", "1");

        let id = mgr.start(&cfg).await.expect("start falhou");
        assert!(!id.as_str().is_empty());

        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        mgr.remove(&id, true).await.expect("remove falhou");
    }

    #[tokio::test]
    #[ignore = "requer Docker daemon"]
    async fn integration_stop_nonexistent_is_error() {
        let mgr = ContainerManager::connect().expect("daemon não encontrado");
        let fake = ContainerId::new("nao-existe-000000000000");
        let err = mgr.stop(&fake).await.unwrap_err();
        assert!(matches!(err, RuntimeError::Docker(_)));
    }

    #[tokio::test]
    #[ignore = "requer Docker daemon"]
    async fn integration_state_nonexistent_is_not_found() {
        let mgr = ContainerManager::connect().expect("daemon não encontrado");
        let fake = ContainerId::new("nao-existe-000000000000");
        let err = mgr.state(&fake).await.unwrap_err();
        assert!(matches!(err, RuntimeError::ContainerNotFound(_)));
    }
}
