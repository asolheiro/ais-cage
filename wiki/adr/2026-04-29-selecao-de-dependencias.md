# ADR-001: Seleção de dependências principais

**Data:** 2026-04-29  
**Status:** Aceito

## Contexto

Precisamos selecionar as bibliotecas que formam a base do projeto para TUI, PTY, Docker, credenciais, persistência, async e i18n. As escolhas devem suportar Linux, macOS Apple Silicon e Windows sem código condicional manual.

## Decisões

| Área | Biblioteca | Versão | Justificativa |
|---|---|---|---|
| TUI | `ratatui` + `crossterm` | 0.29 / 0.28 | Padrão de fato para TUI em Rust; crossterm abstrai diferenças de terminal entre plataformas |
| PTY | `portable-pty` | 0.8 | Originado no WezTerm; único crate com abstração PTY confiável para os três SOs |
| Docker | `bollard` | 0.18 | Wrapper async nativo sobre a Docker Engine API HTTP; suporta Unix socket e named pipe (Windows) |
| Credenciais | `keyring` | 3 | Integra com Keychain (macOS), Secret Service (Linux) e Credential Manager (Windows) sem código condicional |
| Persistência | `rusqlite` (feature `bundled`) | 0.32 | SQLite embutido evita dependência de sistema; feature `bundled` compila a libsqlite3 junto ao binário |
| Async | `tokio` (features `full`) | 1 | Runtime padrão do ecossistema; necessário para `bollard` e operações I/O assíncronas |
| Erros | `thiserror` + `anyhow` | 2 / 1 | `thiserror` para tipos de erro de biblioteca; `anyhow` para propagação no binário |
| Logging | `tracing` + `tracing-subscriber` | 0.1 / 0.3 | Structured logging; `EnvFilter` permite controle via `RUST_LOG` sem recompilação |
| Serialização | `serde` + `serde_json` + `toml` | 1 / 1 / 0.8 | Stack padrão; `toml` para config e templates, `json` para `.ais-cage.json` |
| IDs | `uuid` (feature `v4`) | 1 | IDs de projeto aleatórios e globalmente únicos |
| Datas | `chrono` | 0.4 | Padrão para manipulação de datas; usado para timestamps de projetos e sessões |
| i18n | `rust-i18n` | 3 | Macro proc que carrega arquivos YAML de `locales/` em tempo de compilação; zero overhead em runtime |
| Paths portáveis | `dirs` | 5 | Fornece `home_dir()`, `data_dir()`, etc. de forma portável entre os três SOs |

## Consequências

- O feature `bundled` do `rusqlite` aumenta o tamanho do binário em ~1 MB mas elimina a dependência de `libsqlite3-dev` no sistema do usuário.
- `rust-i18n` carrega as strings em tempo de compilação via macro; adicionar uma nova língua exige recompilação mas não mudança de código.
- `bollard` requer Docker Engine rodando; no Windows isso implica Docker Desktop com WSL2 ou Hyper-V (documentar como pré-requisito de instalação).
