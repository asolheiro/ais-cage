# Feature: cage::runtime

**Status:** Completo (lógica de configuração + manager Docker)  
**Módulo:** `src/runtime/`

## Subcomponentes

### `config` — Tipos de configuração de container

- `ImageRef`: newtype com `name` e `tag`; `FromStr` aceita `name:tag` ou `name` (defaults para `latest`); `claude_code()` aponta para `ghcr.io/anthropics/claude-code:latest`
- `VolumeMount`: bind-mount tipado com `host_path`, `container_path` e flag `read_only`; `to_bind_string()` gera o formato `host:container[:ro]` da Docker API
- `ContainerConfig`: builder para a configuração completa de um container — imagem, nome, mounts, env vars, cmd e restart policy; `env_strings()` serializa para `KEY=VALUE`

### `manager` — Ciclo de vida Docker via bollard

- `ContainerManager::connect()`: conecta ao daemon via socket padrão do SO (Unix socket / named pipe Windows)
- `ensure_image()`: faz pull da imagem consumindo o stream de progresso; no-op se já existir localmente
- `start()`: cria + inicia o container com TTY + stdin abertos (necessário para PTY), retorna `ContainerId`
- `stop()`: SIGTERM + timeout 10s via Docker API
- `remove()`: para e remove (com flag `force` para containers em execução)
- `state()`: inspeciona o container e retorna `ContainerState` — `Running | Paused | Exited(code) | Unknown`
- `list_by_prefix()`: filtra containers por prefixo de nome (para listagem de projetos)

## Decisões de design

- `ContainerId` é um newtype opaco sobre `String`; não expõe o ID Docker diretamente na API pública para permitir futura mudança de backend
- Os testes de integração Docker são marcados com `#[ignore]` e rodam via `cargo test -- --ignored`; os testes de lógica pura (configuração, parsing de imagem, estado) rodam sempre
- `tty: true` + `open_stdin: true` são obrigatórios para que o módulo `cage::terminal` possa conectar um PTY ao container

## Testes

| Categoria | Quantidade | Como rodar |
|---|---|---|
| Lógica pura (config, parsing) | 10 | `cargo test` |
| Integração Docker | 3 | `cargo test -- --ignored` |
