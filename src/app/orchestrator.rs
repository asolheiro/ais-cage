use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tracing::{error, info, warn};

use crate::config::AppConfig;
use crate::projects::{db, InitTemplate, Project, Stack};
use crate::runtime::{ContainerConfig, ContainerManager, ImageRef, VolumeMount};
use crate::terminal::{PtySession, PtySize, SessionEvent};
use crate::ui::{AppState, Focus};

use super::{PtyBuffer, WizardState};

/// Eventos internos produzidos pelo orquestrador para o loop principal.
#[derive(Debug)]
pub enum OrchestratorEvent {
    /// Bytes recebidos do PTY ativo.
    PtyOutput(Vec<u8>),
    /// Processo PTY encerrou com código de saída.
    PtyExited(u32),
    /// Lista de projetos atualizada (após criar/arquivar).
    ProjectsReloaded(Vec<Project>),
}

/// Orquestrador: conecta projetos, runtime Docker e sessão PTY.
pub struct App {
    pub state: AppState,
    pub pty_buffer: PtyBuffer,
    pub wizard: Option<WizardState>,
    pub config: AppConfig,
    db_path: PathBuf,
    event_tx: mpsc::UnboundedSender<OrchestratorEvent>,
    pub event_rx: mpsc::UnboundedReceiver<OrchestratorEvent>,
    /// Sessão PTY ativa (se houver projeto aberto).
    active_session: Option<Arc<Mutex<PtySession>>>,
}

impl App {
    /// Cria o App carregando projetos do SQLite e configuração do disco.
    pub fn new(db_path: PathBuf) -> anyhow::Result<Self> {
        let config = AppConfig::load(&AppConfig::default_path()).unwrap_or_default();
        let pty_buffer = PtyBuffer::new(config.ui.pty_buffer_lines);

        let conn = db::open(&db_path)?;
        let projects = db::list_all(&conn)?;
        let state = AppState::new(projects);

        let (event_tx, event_rx) = mpsc::unbounded_channel();

        Ok(Self {
            state,
            pty_buffer,
            wizard: None,
            config,
            db_path,
            event_tx,
            event_rx,
            active_session: None,
        })
    }

    // ── Wizard ────────────────────────────────────────────────────────────

    pub fn start_new_project_wizard(&mut self) {
        self.wizard = Some(WizardState::new());
    }

    pub fn wizard_active(&self) -> bool {
        self.wizard.is_some()
    }

    /// Finaliza o wizard: cria projeto, grava CLAUDE.md, inicia container e PTY.
    pub async fn finish_wizard(&mut self) -> anyhow::Result<()> {
        let wizard = match self.wizard.take() {
            Some(w) => w,
            None => return Ok(()),
        };

        if wizard.step == super::wizard::WizardStep::Cancelled {
            return Ok(());
        }

        let template = wizard.into_template();
        self.create_project(template).await
    }

    // ── Criação de projeto ─────────────────────────────────────────────────

    async fn create_project(&mut self, template: InitTemplate) -> anyhow::Result<()> {
        let get = |key: &str| {
            template
                .fields
                .iter()
                .find(|f| f.key == key)
                .map(|f| f.value.clone())
                .unwrap_or_default()
        };

        let project_name = {
            let n = get("project_name");
            if n.is_empty() {
                "sem-nome".into()
            } else {
                n
            }
        };

        let project_dir = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".ais-cage")
            .join("projects")
            .join(uuid::Uuid::new_v4().to_string());

        std::fs::create_dir_all(&project_dir)?;

        let claude_md = template.render_claude_md()?;
        std::fs::write(project_dir.join("CLAUDE.md"), &claude_md)?;

        let project = Project::new(
            &project_name,
            get("goal"),
            Stack::new(get("stack")),
            project_dir.clone(),
        );

        let conn = db::open(&self.db_path)?;
        db::insert(&conn, &project)?;

        info!(name = %project_name, path = ?project_dir, "projeto criado");

        self.state.sidebar.projects = db::list_all(&conn)?;
        self.state.active_project_name = Some(project_name.clone());

        let tx = self.event_tx.clone();
        let docker_cfg = self.config.docker.clone();

        tokio::spawn(async move {
            if let Err(e) = start_container_and_pty(project, docker_cfg, tx).await {
                error!(error = %e, "falha ao iniciar container/PTY");
            }
        });

        self.state.focus = Focus::Terminal;
        Ok(())
    }

    // ── Eventos ───────────────────────────────────────────────────────────

    /// Processa eventos pendentes do canal interno (não-bloqueante).
    pub fn drain_events(&mut self) {
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                OrchestratorEvent::PtyOutput(data) => {
                    self.pty_buffer.push(&data);
                }
                OrchestratorEvent::PtyExited(code) => {
                    info!(exit_code = code, "sessão PTY encerrou");
                    self.active_session = None;
                }
                OrchestratorEvent::ProjectsReloaded(projects) => {
                    self.state.sidebar.projects = projects;
                }
            }
        }
    }

    /// Envia input do usuário para o PTY ativo.
    pub fn send_input(&self, data: &[u8]) {
        if let Some(session) = &self.active_session {
            if let Ok(s) = session.lock() {
                if let Err(e) = s.write(data) {
                    warn!(error = %e, "falha ao escrever no PTY");
                }
            }
        }
    }

    pub fn has_active_session(&self) -> bool {
        self.active_session.is_some()
    }
}

// ── Função de background ──────────────────────────────────────────────────────

async fn start_container_and_pty(
    project: Project,
    docker_cfg: crate::config::DockerConfig,
    tx: mpsc::UnboundedSender<OrchestratorEvent>,
) -> anyhow::Result<()> {
    let mgr = ContainerManager::connect()?;

    let image = ImageRef::from_str_lossy(&docker_cfg.image);
    mgr.ensure_image(&image.full()).await?;

    let container_name = format!(
        "ais-cage-{}",
        project.id.as_str().split('-').next().unwrap_or("proj")
    );

    let mount = VolumeMount::new(
        project.path.clone(),
        PathBuf::from(&docker_cfg.workspace_path),
    );

    let cfg = ContainerConfig::new(&container_name, image)
        .with_mount(mount)
        .with_cmd(docker_cfg.cmd.clone());

    let _container_id = mgr.start(&cfg).await?;
    info!(container = %container_name, "container iniciado, conectando PTY");

    // Conecta PTY via `docker exec -it <name> <cmd>`
    let mut exec_args = vec!["exec".to_string(), "-it".to_string(), container_name];
    exec_args.extend(docker_cfg.cmd);

    let mut cmd = portable_pty::CommandBuilder::new("docker");
    cmd.args(exec_args.iter().map(String::as_str));

    let mut session = PtySession::spawn(cmd, PtySize::default())?;

    loop {
        match session.next_event().await {
            Some(SessionEvent::Output(data)) => {
                if tx.send(OrchestratorEvent::PtyOutput(data)).is_err() {
                    break;
                }
            }
            Some(SessionEvent::Exited(code)) => {
                let _ = tx.send(OrchestratorEvent::PtyExited(code));
                break;
            }
            None => break,
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn temp_app() -> (App, TempDir) {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("test.sqlite");
        let app = App::new(db_path).expect("App::new falhou");
        (app, dir)
    }

    #[test]
    fn app_new_starts_with_empty_projects() {
        let (app, _dir) = temp_app();
        assert!(app.state.sidebar.projects.is_empty());
    }

    #[test]
    fn app_new_loads_default_config() {
        let (app, _dir) = temp_app();
        assert!(!app.config.docker.image.is_empty());
        assert!(!app.config.docker.cmd.is_empty());
    }

    #[test]
    fn wizard_starts_inactive() {
        let (app, _dir) = temp_app();
        assert!(!app.wizard_active());
    }

    #[test]
    fn start_wizard_activates_it() {
        let mut app = temp_app().0;
        app.start_new_project_wizard();
        assert!(app.wizard_active());
    }

    #[test]
    fn drain_events_processes_pty_output() {
        let (mut app, _dir) = temp_app();
        app.event_tx
            .send(OrchestratorEvent::PtyOutput(b"linha de saida\n".to_vec()))
            .unwrap();
        app.drain_events();
        assert_eq!(app.pty_buffer.line_count(), 1);
    }

    #[test]
    fn drain_events_handles_pty_exited() {
        let (mut app, _dir) = temp_app();
        app.event_tx.send(OrchestratorEvent::PtyExited(0)).unwrap();
        app.drain_events();
        assert!(!app.has_active_session());
    }

    #[test]
    fn drain_events_reloads_projects() {
        let (mut app, _dir) = temp_app();
        let fake = vec![Project::new(
            "recarregado",
            "obj",
            Stack::new("rust"),
            PathBuf::from("/tmp"),
        )];
        app.event_tx
            .send(OrchestratorEvent::ProjectsReloaded(fake))
            .unwrap();
        app.drain_events();
        assert_eq!(app.state.sidebar.projects[0].name, "recarregado");
    }

    #[test]
    fn has_active_session_false_by_default() {
        let (app, _dir) = temp_app();
        assert!(!app.has_active_session());
    }

    #[test]
    fn config_image_override_respected() {
        let (mut app, _dir) = temp_app();
        app.config.docker.image = "alpine:latest".into();
        app.config.docker.cmd = vec!["sh".into()];
        assert_eq!(app.config.docker.image, "alpine:latest");
    }
}
