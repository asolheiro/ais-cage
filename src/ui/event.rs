use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Ações lógicas da aplicação derivadas de eventos de teclado.
/// Desacopla o mapeamento de teclas da lógica de estado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAction {
    Quit,
    FocusSidebar,
    FocusTerminal,
    TogglePalette,
    SidebarNext,
    SidebarPrev,
    SidebarOpen,
    /// Tecla que deve ser repassada diretamente ao PTY (modo terminal).
    PassThrough(KeyEvent),
    /// Evento ignorado / sem ação mapeada.
    None,
}

/// Eventos que a aplicação pode processar, além de teclas.
#[derive(Debug)]
pub enum AppEvent {
    Key(KeyEvent),
    /// Saída do processo PTY a ser renderizada no painel principal.
    PtyOutput(Vec<u8>),
    /// Processo PTY encerrou.
    PtyExited(u32),
    /// Solicitação de repintura forçada (ex.: resize de janela).
    Redraw,
    /// Tokens consumidos na sessão atual (atualização periódica).
    TokensUpdate(u64),
}

/// Converte um `KeyEvent` em uma `KeyAction` dependendo do foco atual.
pub fn key_to_action(event: KeyEvent, palette_open: bool, in_terminal: bool) -> KeyAction {
    // Ctrl+C e Ctrl+Q sempre encerram, exceto quando a paleta está aberta
    if !palette_open {
        match (event.code, event.modifiers) {
            (KeyCode::Char('c'), KeyModifiers::CONTROL)
            | (KeyCode::Char('q'), KeyModifiers::CONTROL) => return KeyAction::Quit,
            _ => {}
        }
    }

    // Escape fecha a paleta se estiver aberta
    if palette_open && event.code == KeyCode::Esc {
        return KeyAction::TogglePalette;
    }

    // Ctrl+P abre/fecha a paleta de comandos em qualquer foco
    if event.code == KeyCode::Char('p') && event.modifiers == KeyModifiers::CONTROL {
        return KeyAction::TogglePalette;
    }

    // Alt+1 / Ctrl+1 foca o sidebar
    if event.code == KeyCode::Char('1')
        && (event.modifiers == KeyModifiers::ALT || event.modifiers == KeyModifiers::CONTROL)
    {
        return KeyAction::FocusSidebar;
    }

    // Alt+2 / Ctrl+2 foca o terminal
    if event.code == KeyCode::Char('2')
        && (event.modifiers == KeyModifiers::ALT || event.modifiers == KeyModifiers::CONTROL)
    {
        return KeyAction::FocusTerminal;
    }

    // Quando o foco está no terminal e a paleta está fechada, passa tudo para o PTY
    if in_terminal && !palette_open {
        return KeyAction::PassThrough(event);
    }

    // Navegação no sidebar
    match event.code {
        KeyCode::Down | KeyCode::Char('j') => KeyAction::SidebarNext,
        KeyCode::Up | KeyCode::Char('k') => KeyAction::SidebarPrev,
        KeyCode::Enter => KeyAction::SidebarOpen,
        KeyCode::Tab => KeyAction::FocusTerminal,
        _ => KeyAction::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn key_ctrl(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::CONTROL)
    }

    fn key_alt(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::ALT)
    }

    #[test]
    fn ctrl_c_quits_outside_palette() {
        let action = key_to_action(key_ctrl(KeyCode::Char('c')), false, false);
        assert_eq!(action, KeyAction::Quit);
    }

    #[test]
    fn ctrl_q_quits_outside_palette() {
        let action = key_to_action(key_ctrl(KeyCode::Char('q')), false, false);
        assert_eq!(action, KeyAction::Quit);
    }

    #[test]
    fn ctrl_c_does_not_quit_inside_palette() {
        // Dentro da paleta Ctrl+C deve ser passado normalmente (sem quit)
        let action = key_to_action(key_ctrl(KeyCode::Char('c')), true, false);
        assert_ne!(action, KeyAction::Quit);
    }

    #[test]
    fn esc_closes_palette_when_open() {
        let action = key_to_action(key(KeyCode::Esc), true, false);
        assert_eq!(action, KeyAction::TogglePalette);
    }

    #[test]
    fn ctrl_p_toggles_palette() {
        let action = key_to_action(key_ctrl(KeyCode::Char('p')), false, false);
        assert_eq!(action, KeyAction::TogglePalette);
    }

    #[test]
    fn ctrl_p_toggles_palette_even_when_open() {
        let action = key_to_action(key_ctrl(KeyCode::Char('p')), true, false);
        assert_eq!(action, KeyAction::TogglePalette);
    }

    #[test]
    fn alt_1_focuses_sidebar() {
        let action = key_to_action(key_alt(KeyCode::Char('1')), false, false);
        assert_eq!(action, KeyAction::FocusSidebar);
    }

    #[test]
    fn alt_2_focuses_terminal() {
        let action = key_to_action(key_alt(KeyCode::Char('2')), false, false);
        assert_eq!(action, KeyAction::FocusTerminal);
    }

    #[test]
    fn arrow_down_in_sidebar_is_next() {
        let action = key_to_action(key(KeyCode::Down), false, false);
        assert_eq!(action, KeyAction::SidebarNext);
    }

    #[test]
    fn j_in_sidebar_is_next() {
        let action = key_to_action(key(KeyCode::Char('j')), false, false);
        assert_eq!(action, KeyAction::SidebarNext);
    }

    #[test]
    fn arrow_up_in_sidebar_is_prev() {
        let action = key_to_action(key(KeyCode::Up), false, false);
        assert_eq!(action, KeyAction::SidebarPrev);
    }

    #[test]
    fn k_in_sidebar_is_prev() {
        let action = key_to_action(key(KeyCode::Char('k')), false, false);
        assert_eq!(action, KeyAction::SidebarPrev);
    }

    #[test]
    fn enter_in_sidebar_opens_project() {
        let action = key_to_action(key(KeyCode::Enter), false, false);
        assert_eq!(action, KeyAction::SidebarOpen);
    }

    #[test]
    fn tab_focuses_terminal_from_sidebar() {
        let action = key_to_action(key(KeyCode::Tab), false, false);
        assert_eq!(action, KeyAction::FocusTerminal);
    }

    #[test]
    fn any_key_in_terminal_is_passthrough() {
        let ev = key(KeyCode::Char('a'));
        let action = key_to_action(ev, false, true);
        assert!(matches!(action, KeyAction::PassThrough(_)));
    }

    #[test]
    fn passthrough_not_triggered_when_palette_open() {
        let action = key_to_action(key(KeyCode::Char('a')), true, true);
        // Com palette aberta, mesmo em terminal, não deve ser passthrough
        assert!(!matches!(action, KeyAction::PassThrough(_)));
    }
}
