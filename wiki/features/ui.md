# Feature: cage::ui

**Status:** Completo (estado, eventos, layout, widgets, loop de eventos no main)  
**Módulo:** `src/ui/`

## Subcomponentes

### `state` — Fonte única da verdade da TUI

- `Focus`: enum `Sidebar | Terminal | CommandPalette`
- `SidebarState`: lista de projetos com índice selecionado; `select_next/prev` com wrap; `by_status` para filtros
- `AppState`: agrega focus, sidebar, tokens da sessão, nome do projeto ativo, flag `palette_open` e flag `quit`
  - `toggle_palette()`: abre/fecha paleta e muda focus automaticamente
  - `open_selected_project()`: promove o projeto selecionado no sidebar para ativo e foca o terminal
  - `add_tokens(n)`: acumula tokens da sessão atual

### `event` — Mapeamento de teclas sem acoplamento à TUI

- `KeyAction`: enum com todas as ações lógicas (`Quit`, `FocusSidebar`, `FocusTerminal`, `TogglePalette`, `SidebarNext/Prev/Open`, `PassThrough`, `None`)
- `AppEvent`: enum de eventos de nível de aplicação (tecla, saída PTY, encerramento PTY, redraw, atualização de tokens)
- `key_to_action(event, palette_open, in_terminal)`: função pura que converte `KeyEvent` → `KeyAction`; testável sem dependência do terminal real

### `layout` — Cálculo de regiões do frame

- `AppLayout::compute(area)`: divide o frame em `sidebar` (22%), `main` (78%) e `status_bar` (1 linha) via `ratatui::Layout`
- `point_in_main/sidebar`: helpers para detecção de clique de mouse (futuro)

### `widgets` — Renderização

- `SidebarWidget`: lista de projetos com símbolo de status (●/◌/○), highlight do item selecionado, borda colorida quando em foco
- `StatusBarWidget`: linha única com nome do projeto ativo (bg cyan), contagem de tokens (bg dark gray) e dica de atalhos
- `CommandPaletteWidget`: overlay centralizado (60%×40%) com lista de comandos disponíveis e borda amarela

### Loop de eventos (`main.rs`)

- Poll com timeout de 16 ms (~60 fps)
- `handle_action`: despacha `KeyAction` para mutações de `AppState`
- Setup/teardown do terminal raw mode e alternate screen via `crossterm`

## Atalhos de teclado

| Tecla | Ação |
|---|---|
| `Ctrl+Q` / `Ctrl+C` | Encerrar |
| `Ctrl+P` | Abrir/fechar paleta de comandos |
| `Esc` | Fechar paleta |
| `Alt+1` / `Ctrl+1` | Focar sidebar |
| `Alt+2` / `Ctrl+2` | Focar terminal |
| `Tab` (no sidebar) | Focar terminal |
| `↓` / `j` | Próximo projeto |
| `↑` / `k` | Projeto anterior |
| `Enter` | Abrir projeto selecionado |

## Testes (44 total nesta feature)

| Módulo | Quantidade |
|---|---|
| `state` | 14 |
| `event` | 15 |
| `layout` | 8 |
| `widgets` | 4 (renderização via `TestBackend`) |
| **Total** | **41** |
