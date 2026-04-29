use ratatui::layout::{Constraint, Direction, Layout, Rect};

/// Regiões calculadas do layout da aplicação para um dado frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppLayout {
    pub sidebar: Rect,
    pub main: Rect,
    pub status_bar: Rect,
}

impl AppLayout {
    /// Calcula as regiões a partir da área total do terminal.
    ///
    /// Layout vertical:
    /// ```text
    /// ┌──────────────────────────────────────────┐
    /// │  sidebar (22%)  │  main panel (78%)       │ ← conteúdo (height - 1)
    /// └──────────────────────────────────────────┘
    /// │              status bar (1 linha)          │
    /// └──────────────────────────────────────────┘
    /// ```
    pub fn compute(area: Rect) -> Self {
        // Divide verticalmente: conteúdo | barra de status (1 linha)
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(1)])
            .split(area);

        let content = rows[0];
        let status_bar = rows[1];

        // Divide o conteúdo horizontalmente: sidebar | painel principal
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(22), Constraint::Percentage(78)])
            .split(content);

        Self {
            sidebar: cols[0],
            main: cols[1],
            status_bar,
        }
    }

    /// Retorna verdadeiro se a área fornecida está contida no painel principal.
    pub fn point_in_main(&self, col: u16, row: u16) -> bool {
        let r = self.main;
        col >= r.x && col < r.x + r.width && row >= r.y && row < r.y + r.height
    }

    /// Retorna verdadeiro se a área fornecida está contida no sidebar.
    pub fn point_in_sidebar(&self, col: u16, row: u16) -> bool {
        let r = self.sidebar;
        col >= r.x && col < r.x + r.width && row >= r.y && row < r.y + r.height
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;

    fn full_screen() -> Rect {
        Rect::new(0, 0, 200, 50)
    }

    #[test]
    fn layout_status_bar_is_one_row() {
        let layout = AppLayout::compute(full_screen());
        assert_eq!(layout.status_bar.height, 1);
        assert_eq!(layout.status_bar.y, 49); // última linha
    }

    #[test]
    fn layout_sidebar_and_main_fill_content_area() {
        let layout = AppLayout::compute(full_screen());
        assert_eq!(layout.sidebar.height, 49);
        assert_eq!(layout.main.height, 49);
        // Juntos cobrem toda a largura
        assert_eq!(layout.sidebar.width + layout.main.width, 200);
    }

    #[test]
    fn layout_sidebar_starts_at_left() {
        let layout = AppLayout::compute(full_screen());
        assert_eq!(layout.sidebar.x, 0);
    }

    #[test]
    fn layout_main_starts_after_sidebar() {
        let layout = AppLayout::compute(full_screen());
        assert_eq!(layout.main.x, layout.sidebar.x + layout.sidebar.width);
    }

    #[test]
    fn layout_sidebar_is_roughly_22_percent() {
        let layout = AppLayout::compute(full_screen());
        // 22% de 200 = 44; ratatui pode arredondar ±1
        let sidebar_pct = layout.sidebar.width as f32 / 200.0;
        assert!(
            (0.20..=0.24).contains(&sidebar_pct),
            "sidebar width {}px ({:.0}%) fora do intervalo esperado",
            layout.sidebar.width,
            sidebar_pct * 100.0
        );
    }

    #[test]
    fn point_in_main_detects_correctly() {
        let layout = AppLayout::compute(full_screen());
        let main = layout.main;
        assert!(layout.point_in_main(main.x, main.y));
        assert!(layout.point_in_main(main.x + main.width - 1, main.y + main.height - 1));
        assert!(!layout.point_in_main(0, 0)); // canto do sidebar
    }

    #[test]
    fn point_in_sidebar_detects_correctly() {
        let layout = AppLayout::compute(full_screen());
        assert!(layout.point_in_sidebar(0, 0));
        assert!(!layout.point_in_sidebar(layout.main.x, 0));
    }

    #[test]
    fn layout_works_with_minimal_area() {
        // Não deve panic em telas muito pequenas
        let tiny = Rect::new(0, 0, 10, 3);
        let layout = AppLayout::compute(tiny);
        assert_eq!(layout.status_bar.height, 1);
    }
}
