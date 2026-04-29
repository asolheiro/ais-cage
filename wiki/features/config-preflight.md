# Feature: cage::config + cage::app::preflight

**Status:** Completo  
**Módulos:** `src/config.rs`, `src/app/preflight.rs`

## cage::config

Configuração global da aplicação lida de `~/.ais-cage/config.toml`.

### Estrutura

```toml
[docker]
image = "ghcr.io/anthropics/claude-code:latest"
cmd = ["claude", "--no-update-notifier"]
workspace_path = "/workspace"
restart_policy = "on-failure"

[ui]
language = "pt-BR"
pty_buffer_lines = 10000
```

### Comportamento

- `AppConfig::load(path)`: se o arquivo não existir, retorna `Default::default()` sem erro
- `#[serde(default)]` em todas as structs: campos ausentes usam o Default, permitindo configs parciais
- `AppConfig::save(path)`: cria diretórios pai se necessário
- `AppConfig::default_path()`: retorna `~/.ais-cage/config.toml` de forma portável via `dirs`
- Na primeira execução, o `main` grava o config.toml padrão para o usuário editar

### Integração no orquestrador

`App` carrega `AppConfig` no `new()` e passa `DockerConfig` para `start_container_and_pty()`. Todos os hard-codes foram removidos:
- Imagem Docker: `config.docker.image`
- Comando do container: `config.docker.cmd`
- Caminho de workspace: `config.docker.workspace_path`
- Buffer PTY: `config.ui.pty_buffer_lines`

### Troca para imagem de teste (alpine)

Para testar sem a imagem Claude, edite `~/.ais-cage/config.toml`:

```toml
[docker]
image = "alpine:latest"
cmd = ["sh"]
```

## cage::app::preflight

Verificações de pré-requisitos executadas antes de entrar no modo raw do terminal.

### Checks

| Check | O que verifica | Falha com |
|---|---|---|
| `check_docker_binary()` | `docker` está no PATH | `DockerNotFound` |
| `check_data_dir()` | `~/.ais-cage/` pode ser criado | `DataDirInaccessible` |
| `check_docker_daemon()` | `docker info` responde | `DockerNotRunning` |

### Comportamento no main

- Todos os checks rodam em paralelo via `Vec`
- Se qualquer um falhar, a TUI não é iniciada e uma mensagem de erro clara é exibida
- `format_errors(&[PreflightError])` gera mensagem numerada amigável ao usuário

## Testes (14 novos)

| Módulo | Quantidade |
|---|---|
| `config` | 7 |
| `preflight` | 5 |
| `orchestrator` (novos) | 2 |
| **Total acumulado** | **138** (+ 3 integração Docker) |
