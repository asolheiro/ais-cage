# Feature: cage::terminal

**Status:** Completo  
**Módulo:** `src/terminal/`

## Subcomponentes

### `pty` — Tipos de tamanho de terminal

- `PtySize`: struct com `cols` e `rows`; default `220×50`; converte para `portable_pty::PtySize` via `to_portable()`

### `session` — Sessão PTY ativa

- `PtySession::spawn(cmd, size)`: abre o par master/slave PTY via `NativePtySystem`, faz fork do processo filho, descarta o slave no pai (necessário para detecção de EOF), obtém writer/reader do master
- Duas threads internas:
  - **Reader thread**: lê bytes do master em buffer de 4 KB, envia `SessionEvent::Output(Vec<u8>)` pelo canal `mpsc`
  - **Waiter thread**: aguarda `child.wait()`, envia `SessionEvent::Exited(code)` quando o processo termina
- `write(&[u8])`: injeta input no processo; falha com `SessionClosed` se `close()` foi chamado
- `resize(PtySize)`: propaga novo tamanho para o master PTY (a ser chamado no evento de resize da TUI)
- `try_next_event()`: poll não-bloqueante via `try_recv`
- `next_event()`: espera assíncrona via `recv().await`
- `close()` / `is_closed()`: controle de ciclo de vida da sessão

## Decisões de design

- Canal `mpsc` com buffer de 256 eventos desacopla a thread de leitura do PTY da thread da TUI, evitando bloqueio ao renderizar frames
- O slave PTY é descartado no processo pai imediatamente após o fork; sem isso, o master nunca recebe EOF quando o filho encerra
- `write` e `resize` são `&self` (não `&mut self`) para permitir uso compartilhado via `Arc` com a TUI futuramente
- Testes `#[cfg(unix)]` isolam comportamentos dependentes de plataforma (ex.: erro ao spawnar comando inválido)

## Testes (10 total)

| Teste | Comportamento verificado |
|---|---|
| `pty_size_default_values` | Default `220×50` |
| `pty_size_custom` | Construção com valores arbitrários |
| `pty_size_to_portable_preserves_dimensions` | Conversão sem perda |
| `pty_size_eq` | Igualdade e desigualdade |
| `spawn_echo_and_receive_output` | Saída de processo capturada via canal |
| `write_to_closed_session_is_error` | `SessionClosed` após `close()` |
| `is_closed_reflects_state` | Flag `closed` coerente |
| `resize_does_not_error_on_active_session` | Resize em sessão ativa |
| `write_sends_input_to_process` | Input ecoado de volta pelo processo |
| `spawn_invalid_command_is_error` (unix) | Erro em comando inexistente |
