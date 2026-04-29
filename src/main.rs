use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::path::PathBuf;
use std::time::Duration;
use tracing_subscriber::{fmt, EnvFilter};

use cage::app::{preflight, App};
use cage::config::AppConfig;
use cage::ui::{
    event::{key_to_action, KeyAction},
    widgets::{
        CommandPaletteWidget, SidebarWidget, StatusBarWidget, TerminalPanelWidget, WizardWidget,
    },
    AppLayout, Focus,
};

#[tokio::main]
async fn main() -> Result<()> {
    fmt().with_env_filter(EnvFilter::from_default_env()).init();

    tracing::info!("ais-cage iniciando");

    // Verifica pré-requisitos antes de entrar no modo raw
    if let Err(errors) = preflight::run().await {
        eprintln!("{}", preflight::format_errors(&errors));
        std::process::exit(1);
    }

    // Garante que o diretório de dados existe
    let data_dir = data_dir();
    std::fs::create_dir_all(&data_dir)?;

    // Grava config.toml padrão se não existir
    let config_path = AppConfig::default_path();
    if !config_path.exists() {
        AppConfig::default().save(&config_path)?;
        tracing::info!(path = ?config_path, "config.toml padrão criado");
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_app(&mut terminal, data_dir.join("db.sqlite")).await;

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(e) = &result {
        eprintln!("Erro: {e}");
    }

    result
}

fn data_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".ais-cage")
}

async fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    db_path: PathBuf,
) -> Result<()> {
    let mut app = App::new(db_path)?;

    loop {
        app.drain_events();

        terminal.draw(|frame| {
            let layout = AppLayout::compute(frame.area());

            frame.render_widget(SidebarWidget::new(&app.state), layout.sidebar);
            frame.render_widget(StatusBarWidget::new(&app.state), layout.status_bar);
            frame.render_widget(
                TerminalPanelWidget::new(
                    &app.pty_buffer,
                    app.state.focus == Focus::Terminal,
                    app.has_active_session(),
                ),
                layout.main,
            );

            if app.state.palette_open {
                frame.render_widget(CommandPaletteWidget, frame.area());
            }

            if let Some(wizard) = &app.wizard {
                frame.render_widget(WizardWidget::new(wizard), frame.area());
            }
        })?;

        if event::poll(Duration::from_millis(16))? {
            if let Event::Key(key_event) = event::read()? {
                if app.wizard_active() {
                    handle_wizard_key(&mut app, key_event).await;
                } else {
                    let in_terminal = app.state.focus == Focus::Terminal;
                    let action = key_to_action(key_event, app.state.palette_open, in_terminal);
                    handle_action(&mut app, action, key_event).await;
                }
            }
        }

        if app.state.quit {
            break;
        }
    }

    Ok(())
}

async fn handle_wizard_key(app: &mut App, key: crossterm::event::KeyEvent) {
    let Some(wizard) = app.wizard.as_mut() else {
        return;
    };

    match key.code {
        KeyCode::Esc => wizard.cancel(),
        KeyCode::Enter | KeyCode::Tab => wizard.advance(),
        KeyCode::BackTab => wizard.back(),
        KeyCode::Backspace => {
            if let Some(f) = wizard.current_field_mut() {
                f.backspace();
            }
        }
        KeyCode::Left => {
            if let Some(f) = wizard.current_field_mut() {
                f.move_left();
            }
        }
        KeyCode::Right => {
            if let Some(f) = wizard.current_field_mut() {
                f.move_right();
            }
        }
        KeyCode::Char(c)
            if key.modifiers == KeyModifiers::NONE || key.modifiers == KeyModifiers::SHIFT =>
        {
            if let Some(f) = wizard.current_field_mut() {
                f.insert_char(c);
            }
        }
        _ => {}
    }

    if app.wizard.as_ref().map(|w| w.is_done()).unwrap_or(false) {
        if let Err(e) = app.finish_wizard().await {
            tracing::error!(error = %e, "falha ao finalizar wizard");
        }
    }
}

async fn handle_action(app: &mut App, action: KeyAction, raw: crossterm::event::KeyEvent) {
    match action {
        KeyAction::Quit => app.state.request_quit(),
        KeyAction::FocusSidebar => app.state.focus_sidebar(),
        KeyAction::FocusTerminal => app.state.focus_terminal(),
        KeyAction::TogglePalette => app.state.toggle_palette(),
        KeyAction::SidebarNext => app.state.sidebar.select_next(),
        KeyAction::SidebarPrev => app.state.sidebar.select_prev(),
        KeyAction::SidebarOpen => app.state.open_selected_project(),
        KeyAction::PassThrough(key) => {
            if let Some(bytes) = key_to_bytes(key) {
                app.send_input(&bytes);
            }
        }
        KeyAction::None => {
            if raw.code == KeyCode::Char('n') && raw.modifiers == KeyModifiers::CONTROL {
                app.start_new_project_wizard();
            }
        }
    }
}

/// Converte `KeyEvent` em sequências de bytes para o PTY.
fn key_to_bytes(key: crossterm::event::KeyEvent) -> Option<Vec<u8>> {
    use KeyCode::*;
    let bytes = match key.code {
        Char(c) => {
            if key.modifiers.contains(KeyModifiers::CONTROL) {
                let b = c as u8;
                if b.is_ascii_alphabetic() {
                    vec![b & 0x1f]
                } else {
                    return None;
                }
            } else {
                let mut buf = [0u8; 4];
                let s = c.encode_utf8(&mut buf);
                s.as_bytes().to_vec()
            }
        }
        Enter => vec![b'\r'],
        Backspace => vec![0x7f],
        Tab => vec![b'\t'],
        Esc => vec![0x1b],
        Up => vec![0x1b, b'[', b'A'],
        Down => vec![0x1b, b'[', b'B'],
        Right => vec![0x1b, b'[', b'C'],
        Left => vec![0x1b, b'[', b'D'],
        _ => return None,
    };
    Some(bytes)
}
