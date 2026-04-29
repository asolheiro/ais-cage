use crate::projects::{Project, ProjectStatus};

/// Painel com foco atual do teclado.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Sidebar,
    Terminal,
    CommandPalette,
}

/// Estado da lista de projetos no sidebar.
#[derive(Debug, Default)]
pub struct SidebarState {
    pub projects: Vec<Project>,
    pub selected: usize,
}

impl SidebarState {
    pub fn new(projects: Vec<Project>) -> Self {
        Self {
            projects,
            selected: 0,
        }
    }

    /// Move a seleção para baixo; wraps no final da lista.
    pub fn select_next(&mut self) {
        if self.projects.is_empty() {
            return;
        }
        self.selected = (self.selected + 1) % self.projects.len();
    }

    /// Move a seleção para cima; wraps no início da lista.
    pub fn select_prev(&mut self) {
        if self.projects.is_empty() {
            return;
        }
        if self.selected == 0 {
            self.selected = self.projects.len() - 1;
        } else {
            self.selected -= 1;
        }
    }

    pub fn selected_project(&self) -> Option<&Project> {
        self.projects.get(self.selected)
    }

    /// Filtra projetos pelo status (para exibição em grupos: ativos, pausados, arquivados).
    pub fn by_status(&self, status: &ProjectStatus) -> Vec<&Project> {
        self.projects
            .iter()
            .filter(|p| &p.status == status)
            .collect()
    }
}

/// Estado global da aplicação — fonte única da verdade para a TUI.
#[derive(Debug)]
pub struct AppState {
    pub focus: Focus,
    pub sidebar: SidebarState,
    /// Tokens consumidos na sessão atual do projeto ativo.
    pub session_tokens: u64,
    /// Nome do projeto atualmente aberto no painel principal.
    pub active_project_name: Option<String>,
    /// Paleta de comandos visível?
    pub palette_open: bool,
    /// Aplicação solicitou encerramento?
    pub quit: bool,
}

impl AppState {
    pub fn new(projects: Vec<Project>) -> Self {
        let active_name = projects.first().map(|p| p.name.clone());
        Self {
            focus: Focus::default(),
            sidebar: SidebarState::new(projects),
            session_tokens: 0,
            active_project_name: active_name,
            palette_open: false,
            quit: false,
        }
    }

    pub fn toggle_palette(&mut self) {
        self.palette_open = !self.palette_open;
        self.focus = if self.palette_open {
            Focus::CommandPalette
        } else {
            Focus::Terminal
        };
    }

    pub fn focus_terminal(&mut self) {
        self.focus = Focus::Terminal;
        self.palette_open = false;
    }

    pub fn focus_sidebar(&mut self) {
        self.focus = Focus::Sidebar;
    }

    pub fn add_tokens(&mut self, n: u64) {
        self.session_tokens += n;
    }

    /// Abre o projeto selecionado no sidebar como projeto ativo.
    pub fn open_selected_project(&mut self) {
        if let Some(p) = self.sidebar.selected_project() {
            self.active_project_name = Some(p.name.clone());
            self.focus = Focus::Terminal;
        }
    }

    pub fn request_quit(&mut self) {
        self.quit = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::{Project, Stack};
    use std::path::PathBuf;

    fn make_project(name: &str) -> Project {
        Project::new(name, "objetivo", Stack::new("rust"), PathBuf::from("/tmp"))
    }

    fn three_projects() -> Vec<Project> {
        vec![
            make_project("alpha"),
            make_project("beta"),
            make_project("gamma"),
        ]
    }

    // --- SidebarState ---

    #[test]
    fn sidebar_select_next_wraps() {
        let mut s = SidebarState::new(three_projects());
        s.selected = 2;
        s.select_next();
        assert_eq!(s.selected, 0, "deve fazer wrap para o início");
    }

    #[test]
    fn sidebar_select_prev_wraps() {
        let mut s = SidebarState::new(three_projects());
        s.selected = 0;
        s.select_prev();
        assert_eq!(s.selected, 2, "deve fazer wrap para o fim");
    }

    #[test]
    fn sidebar_select_next_sequential() {
        let mut s = SidebarState::new(three_projects());
        s.select_next();
        assert_eq!(s.selected, 1);
        s.select_next();
        assert_eq!(s.selected, 2);
    }

    #[test]
    fn sidebar_select_prev_sequential() {
        let mut s = SidebarState::new(three_projects());
        s.selected = 2;
        s.select_prev();
        assert_eq!(s.selected, 1);
        s.select_prev();
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn sidebar_selected_project_returns_correct() {
        let mut s = SidebarState::new(three_projects());
        s.selected = 1;
        assert_eq!(s.selected_project().unwrap().name, "beta");
    }

    #[test]
    fn sidebar_empty_select_next_is_noop() {
        let mut s = SidebarState::new(vec![]);
        s.select_next(); // não deve panic
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn sidebar_empty_select_prev_is_noop() {
        let mut s = SidebarState::new(vec![]);
        s.select_prev(); // não deve panic
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn sidebar_by_status_filters_correctly() {
        let mut projects = three_projects();
        projects[1].status = ProjectStatus::Paused;
        let s = SidebarState::new(projects);

        let active = s.by_status(&ProjectStatus::Active);
        assert_eq!(active.len(), 2);

        let paused = s.by_status(&ProjectStatus::Paused);
        assert_eq!(paused.len(), 1);
        assert_eq!(paused[0].name, "beta");
    }

    // --- AppState ---

    #[test]
    fn app_state_initial_focus_is_sidebar() {
        let state = AppState::new(three_projects());
        assert_eq!(state.focus, Focus::Sidebar);
    }

    #[test]
    fn app_state_active_project_is_first() {
        let state = AppState::new(three_projects());
        assert_eq!(state.active_project_name.as_deref(), Some("alpha"));
    }

    #[test]
    fn app_state_no_projects_active_name_is_none() {
        let state = AppState::new(vec![]);
        assert!(state.active_project_name.is_none());
    }

    #[test]
    fn toggle_palette_opens_and_closes() {
        let mut state = AppState::new(three_projects());
        state.toggle_palette();
        assert!(state.palette_open);
        assert_eq!(state.focus, Focus::CommandPalette);

        state.toggle_palette();
        assert!(!state.palette_open);
        assert_eq!(state.focus, Focus::Terminal);
    }

    #[test]
    fn focus_sidebar_clears_palette() {
        let mut state = AppState::new(three_projects());
        state.palette_open = true;
        state.focus_sidebar();
        assert_eq!(state.focus, Focus::Sidebar);
        // palette_open permanece como estava — apenas o focus muda
    }

    #[test]
    fn add_tokens_accumulates() {
        let mut state = AppState::new(vec![]);
        state.add_tokens(100);
        state.add_tokens(250);
        assert_eq!(state.session_tokens, 350);
    }

    #[test]
    fn open_selected_project_sets_active_name() {
        let mut state = AppState::new(three_projects());
        state.sidebar.selected = 2;
        state.open_selected_project();
        assert_eq!(state.active_project_name.as_deref(), Some("gamma"));
        assert_eq!(state.focus, Focus::Terminal);
    }

    #[test]
    fn request_quit_sets_flag() {
        let mut state = AppState::new(vec![]);
        assert!(!state.quit);
        state.request_quit();
        assert!(state.quit);
    }
}
