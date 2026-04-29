use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph, Widget, Wrap},
};

use crate::app::{PtyBuffer, WizardState};
use crate::projects::ProjectStatus;

use super::state::{AppState, Focus};

// ── Sidebar ───────────────────────────────────────────────────────────────────

pub struct SidebarWidget<'a> {
    state: &'a AppState,
}

impl<'a> SidebarWidget<'a> {
    pub fn new(state: &'a AppState) -> Self {
        Self { state }
    }
}

impl Widget for SidebarWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let focused = self.state.focus == Focus::Sidebar;
        let border_style = if focused {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Projetos ")
            .border_style(border_style);

        let items: Vec<ListItem> = self
            .state
            .sidebar
            .projects
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let status_symbol = match p.status {
                    ProjectStatus::Active => "● ",
                    ProjectStatus::Paused => "◌ ",
                    ProjectStatus::Archived => "○ ",
                };
                let style = if i == self.state.sidebar.selected {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };
                ListItem::new(Line::from(vec![
                    Span::styled(status_symbol, style),
                    Span::styled(p.name.clone(), style),
                ]))
            })
            .collect();

        let list = List::new(items).block(block);
        Widget::render(list, area, buf);
    }
}

// ── Status bar ────────────────────────────────────────────────────────────────

pub struct StatusBarWidget<'a> {
    state: &'a AppState,
}

impl<'a> StatusBarWidget<'a> {
    pub fn new(state: &'a AppState) -> Self {
        Self { state }
    }
}

impl Widget for StatusBarWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let project_name = self.state.active_project_name.as_deref().unwrap_or("—");
        let left = format!(" {} ", project_name);
        let tokens = format!(" Tokens: {} ", self.state.session_tokens);
        let hints = " Ctrl+P: paleta  Ctrl+N: novo  Alt+1: sidebar  Alt+2: terminal  Ctrl+Q: sair ";

        let line = Line::from(vec![
            Span::styled(left, Style::default().fg(Color::Black).bg(Color::Cyan)),
            Span::styled(
                tokens,
                Style::default().fg(Color::White).bg(Color::DarkGray),
            ),
            Span::styled(hints, Style::default().fg(Color::DarkGray).bg(Color::Black)),
        ]);

        Paragraph::new(line).render(area, buf);
    }
}

// ── Paleta de comandos ────────────────────────────────────────────────────────

pub struct CommandPaletteWidget;

impl Widget for CommandPaletteWidget {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let w = (area.width as f32 * 0.6) as u16;
        let h = (area.height as f32 * 0.4) as u16;
        let x = area.x + (area.width.saturating_sub(w)) / 2;
        let y = area.y + (area.height.saturating_sub(h)) / 2;
        let palette_area = Rect::new(x, y, w, h);

        let commands = [
            " /compact  — compactar contexto",
            " /usage    — ver uso de tokens",
            " /init     — reinicializar CLAUDE.md",
            " /clear    — limpar conversa",
            " Ctrl+N    — novo projeto",
        ];

        let items: Vec<ListItem> = commands.iter().map(|&c| ListItem::new(c)).collect();

        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Paleta de Comandos  [Esc para fechar] ")
            .border_style(Style::default().fg(Color::Yellow));

        let list = List::new(items)
            .block(block)
            .highlight_style(Style::default().fg(Color::Black).bg(Color::Yellow));

        Widget::render(list, palette_area, buf);
    }
}

// ── Painel PTY ────────────────────────────────────────────────────────────────

/// Renderiza o conteúdo do buffer PTY no painel principal.
pub struct TerminalPanelWidget<'a> {
    buffer: &'a PtyBuffer,
    focused: bool,
    has_session: bool,
}

impl<'a> TerminalPanelWidget<'a> {
    pub fn new(buffer: &'a PtyBuffer, focused: bool, has_session: bool) -> Self {
        Self {
            buffer,
            focused,
            has_session,
        }
    }
}

impl Widget for TerminalPanelWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let border_style = if self.focused {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        // Área interna (descontando bordas)
        let inner_height = area.height.saturating_sub(2) as usize;

        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Terminal ")
            .border_style(border_style);

        if !self.has_session {
            let msg = if self.buffer.line_count() == 0 {
                "Nenhuma sessão ativa. Selecione um projeto no sidebar (Enter) ou crie um novo (Ctrl+N)."
            } else {
                "Sessão encerrada."
            };
            let paragraph = Paragraph::new(msg)
                .block(block)
                .style(Style::default().fg(Color::DarkGray))
                .wrap(Wrap { trim: false });
            Widget::render(paragraph, area, buf);
            return;
        }

        // Exibe as últimas N linhas do buffer (scroll implícito)
        let lines: Vec<Line> = self
            .buffer
            .last_lines(inner_height)
            .map(|l| Line::from(Span::raw(l.to_string())))
            .collect();

        // Linha parcial (em digitação, sem \n)
        let mut all_lines = lines;
        if let Some(partial) = self.buffer.partial_line() {
            all_lines.push(Line::from(vec![
                Span::styled(partial.to_string(), Style::default().fg(Color::White)),
                Span::styled("█", Style::default().fg(Color::Cyan)), // cursor visual
            ]));
        }

        let paragraph = Paragraph::new(all_lines)
            .block(block)
            .wrap(Wrap { trim: false });

        Widget::render(paragraph, area, buf);
    }
}

// ── Wizard de novo projeto ────────────────────────────────────────────────────

/// Overlay centralizado com o formulário de criação de projeto.
pub struct WizardWidget<'a> {
    wizard: &'a WizardState,
}

impl<'a> WizardWidget<'a> {
    pub fn new(wizard: &'a WizardState) -> Self {
        Self { wizard }
    }
}

impl Widget for WizardWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let w = area.width.min(70);
        let field_count = self.wizard.fields.len() as u16;
        // 2 (bordas) + 2 (título/instrução) + N campos × 3 linhas + 1 (rodapé)
        let h = (2 + 2 + field_count * 3 + 1).min(area.height);
        let x = area.x + (area.width.saturating_sub(w)) / 2;
        let y = area.y + (area.height.saturating_sub(h)) / 2;
        let wizard_area = Rect::new(x, y, w, h);

        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Novo Projeto — Preencha os campos (Enter: avançar  Esc: cancelar) ")
            .border_style(Style::default().fg(Color::Green));

        let current_idx = self.wizard.current_field_index().unwrap_or(usize::MAX);

        let mut lines: Vec<Line> = Vec::new();
        lines.push(Line::from(""));

        for (i, field) in self.wizard.fields.iter().enumerate() {
            let is_active = i == current_idx;
            let label_style = if is_active {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else if i < current_idx {
                Style::default().fg(Color::DarkGray)
            } else {
                Style::default().fg(Color::Gray)
            };

            lines.push(Line::from(Span::styled(
                format!("  {} ", field.label_pt),
                label_style,
            )));

            let value_display = format!("  {} ", field.value);

            let value_style = if is_active {
                Style::default().fg(Color::White).bg(Color::DarkGray)
            } else {
                Style::default().fg(Color::Gray)
            };

            lines.push(Line::from(Span::styled(value_display, value_style)));
            lines.push(Line::from(""));
        }

        let paragraph = Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false });

        Widget::render(paragraph, wizard_area, buf);
    }
}

// ── Testes ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::{Project, Stack};
    use ratatui::{backend::TestBackend, Terminal};
    use std::path::PathBuf;

    fn make_state(names: &[&str]) -> AppState {
        let projects = names
            .iter()
            .map(|&n| Project::new(n, "obj", Stack::new("rust"), PathBuf::from("/tmp")))
            .collect();
        AppState::new(projects)
    }

    fn render_to_string(state: &AppState, width: u16, height: u16) -> String {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                let layout = super::super::layout::AppLayout::compute(frame.area());
                frame.render_widget(SidebarWidget::new(state), layout.sidebar);
                frame.render_widget(StatusBarWidget::new(state), layout.status_bar);
            })
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        buf.content()
            .iter()
            .map(|c| c.symbol().to_string())
            .collect()
    }

    #[test]
    fn sidebar_renders_project_names() {
        let state = make_state(&["alpha", "beta"]);
        let output = render_to_string(&state, 80, 20);
        assert!(output.contains("alpha"));
        assert!(output.contains("beta"));
    }

    #[test]
    fn status_bar_renders_token_count() {
        let mut state = make_state(&["meu-projeto"]);
        state.add_tokens(1234);
        let output = render_to_string(&state, 80, 20);
        assert!(output.contains("1234"));
    }

    #[test]
    fn status_bar_renders_project_name() {
        let state = make_state(&["meu-projeto"]);
        let output = render_to_string(&state, 80, 20);
        assert!(output.contains("meu-projeto"));
    }

    #[test]
    fn sidebar_renders_without_panic_when_empty() {
        let state = make_state(&[]);
        render_to_string(&state, 80, 20);
    }

    #[test]
    fn terminal_panel_renders_placeholder_when_no_session() {
        let buf = PtyBuffer::default();
        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                frame.render_widget(TerminalPanelWidget::new(&buf, true, false), frame.area());
            })
            .unwrap();
        let content: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol().to_string())
            .collect();
        assert!(content.contains("Nenhuma"));
    }

    #[test]
    fn terminal_panel_renders_pty_lines() {
        let mut pty_buf = PtyBuffer::default();
        pty_buf.push(b"hello from pty\n");

        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                frame.render_widget(TerminalPanelWidget::new(&pty_buf, true, true), frame.area());
            })
            .unwrap();
        let content: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol().to_string())
            .collect();
        assert!(content.contains("hello from pty"));
    }

    #[test]
    fn wizard_widget_renders_fields() {
        let wizard = WizardState::new();
        let backend = TestBackend::new(80, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                frame.render_widget(WizardWidget::new(&wizard), frame.area());
            })
            .unwrap();
        let content: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol().to_string())
            .collect();
        // Label do primeiro campo deve aparecer
        assert!(content.contains("Nome do projeto"));
    }
}
