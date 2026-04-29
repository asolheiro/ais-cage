# Feature: cage::app — Orquestrador

**Status:** Completo  
**Módulo:** `src/app/`

## Subcomponentes

### `buffer` — PtyBuffer

Acumula bytes brutos do PTY e os expõe como linhas para a TUI:
- `push(&[u8])`: processa chunks arbitrários, separa por `\n`, strip de `\r`
- `last_lines(n)`: retorna as últimas N linhas para scroll implícito
- `partial_line()`: linha em formação (sem `\n` final), exibida com cursor visual `█`
- `clear()`: equivalente ao `/clear` do Claude Code
- `max_lines`: limite configurável (default 10.000) com evicção FIFO das mais antigas

### `wizard` — WizardState

Formulário TUI de criação de projeto com 6 campos (igual ao `InitTemplate`):
- `WizardStep`: enum `FillingField(usize) | Confirmed | Cancelled`
- `WizardField`: campo com cursor de byte para edição inline — `insert_char`, `backspace`, `move_left/right`
- `advance()` / `back()`: navegação entre campos; `advance()` no último confirma
- `into_template()`: constrói `InitTemplate` com os valores preenchidos

### `orchestrator` — App

Fonte única de estado da aplicação:
- `App::new(db_path)`: carrega projetos do SQLite, cria canais `mpsc::unbounded`
- `start_new_project_wizard()` / `finish_wizard()`: ciclo de vida do wizard
- `create_project(template)`: gera CLAUDE.md → grava em `~/.ais-cage/projects/<uuid>/` → persiste no SQLite → spawna task Tokio para subir container + PTY
- `drain_events()`: consome canal interno não-bloqueante — `PtyOutput`, `PtyExited`, `ProjectsReloaded`
- `send_input(&[u8])`: encaminha bytes do teclado ao PTY via `Arc<Mutex<PtySession>>`

### Novos widgets (`src/ui/widgets.rs`)

- `TerminalPanelWidget`: renderiza `PtyBuffer` no painel principal; placeholder quando sem sessão; cursor visual na linha parcial
- `WizardWidget`: overlay centralizado (70 cols × dinâmico) com todos os campos, label colorido por estado (ativo/preenchido/pendente)

## Fluxo completo de criação de projeto

```
Ctrl+N
  → App::start_new_project_wizard()
  → WizardWidget exibido (overlay)
  → usuário preenche 6 campos (Enter avança, Tab avança, BackTab volta, Esc cancela)
  → WizardStep::Confirmed
  → App::finish_wizard()
    → InitTemplate::render_claude_md() → grava CLAUDE.md
    → db::insert() → SQLite
    → tokio::spawn → ContainerManager::start() → PtySession::spawn()
    → eventos PtyOutput chegam via mpsc → PtyBuffer → TUI
```

## Integração no main.rs

- `#[tokio::main]` — runtime assíncrono para Docker + PTY
- Loop principal: `drain_events()` → `draw()` → `poll(16ms)`
- `handle_wizard_key()`: captura teclado quando wizard ativo; chama `finish_wizard().await` ao confirmar
- `handle_action()`: despacha `KeyAction` → mutações de `AppState`; `Ctrl+N` abre wizard
- `key_to_bytes()`: converte `KeyEvent` em sequências de escape ANSI para envio ao PTY

## Testes (32 novos nesta feature)

| Módulo | Quantidade |
|---|---|
| `buffer` | 11 |
| `wizard` | 12 |
| `orchestrator` | 5 |
| `widgets` (novos) | 3 |
| **Total acumulado** | **121** |
