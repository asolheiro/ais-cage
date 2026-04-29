# AIs-Cage

> Terminal encapsulado em Rust para execução controlada do Claude Code CLI, com gerenciamento de projetos, persistência e otimização agressiva de tokens.

AIs-Cage encapsula o Claude Code CLI dentro de **containers Docker isolados por projeto**. Cada projeto tem seu próprio ambiente reproduzível, credenciais injetadas via keychain do SO e três camadas de compressão de contexto que reduzem o consumo de tokens em 60–95%.

---

## Funcionalidades

- **Interface TUI** — sidebar de projetos, painel de terminal, barra de status e paleta de comandos (`Ctrl+P`)
- **Isolamento por container** — cada projeto roda em um container Docker independente com volume persistente
- **Wizard de criação** — formulário guiado que gera o `CLAUDE.md` inicial antes do `/init`, evitando prompts exploratórios
- **Credenciais seguras** — token de API injetado via keychain (Keychain/GNOME Keyring/Credential Manager), nunca escrito em disco
- **Persistência SQLite** — metadados de projetos, histórico de sessões e contagem de tokens
- **Três camadas de otimização de tokens** (ver seção abaixo)

---

## Pré-requisitos

| Dependência | Versão mínima | Observação |
|---|---|---|
| [Docker](https://docs.docker.com/get-docker/) | 20.10+ | Docker Desktop no macOS/Windows; Engine no Linux |
| Rust + Cargo | 1.75+ | `rustup.rs` |

No Windows, o Docker Desktop requer backend **WSL2 ou Hyper-V**.

---

## Instalação

```bash
# Clone o repositório
git clone <url-do-repositório> && cd ais-cage

# Compile e instale o binário
make install
# equivalente a: cargo install --path .
```

O binário `ais-cage` é instalado em `~/.cargo/bin/`.

---

## Uso rápido

```bash
ais-cage
```

Na primeira execução, `~/.ais-cage/config.toml` é criado com os valores padrão.

### Atalhos de teclado

| Tecla | Ação |
|---|---|
| `Alt+1` / `Ctrl+1` | Foca o sidebar |
| `Alt+2` / `Ctrl+2` | Foca o terminal |
| `Tab` | Sidebar → Terminal |
| `↑` / `k` | Projeto anterior |
| `↓` / `j` | Próximo projeto |
| `Enter` | Abre projeto selecionado |
| `Ctrl+N` | Novo projeto (wizard) |
| `Ctrl+P` | Paleta de comandos |
| `Ctrl+Q` / `Ctrl+C` | Encerra |

---

## Configuração

O arquivo `~/.ais-cage/config.toml` é gerado automaticamente na primeira execução:

```toml
[docker]
image = "ghcr.io/anthropics/claude-code:latest"
cmd = ["claude", "--no-update-notifier"]
workspace_path = "/workspace"
restart_policy = "on-failure"

[ui]
language = "pt-BR"          # ou "en"
pty_buffer_lines = 10000
```

Para testar com uma imagem leve antes de ter acesso à imagem oficial:

```bash
make config-alpine   # muda para alpine:latest com cmd = ["sh"]
make config-claude   # restaura para a imagem do Claude Code
```

---

## Camadas de otimização de tokens

Três mecanismos complementares reduzem o consumo da janela de contexto do modelo.

### Camada 1 — RTK (Rust Token Killer)

Proxy CLI transparente dentro do container. Comprime a saída de comandos shell (`git`, `cargo`, `go test`, etc.) antes de atingirem o contexto. Configurado automaticamente na inicialização do projeto.

**Redução típica: 60–90%**

### Camada 2 — LSP via MCP

Servidor de linguagem provisionado por projeto e exposto ao Claude Code via MCP. Substitui buscas por grep em arquivos completos por consultas estruturadas de símbolo.

| Linguagem | Servidor LSP |
|---|---|
| Rust | `rust-analyzer` |
| Python | `pyright` |
| Go | `gopls` |
| TypeScript / JavaScript | `tsserver` |
| Java | `jdtls` |

**Redução típica: 90–95%** comparado a grep em arquivos

### Camada 3 — Inteligência estrutural de código

Ferramentas baseadas em tree-sitter/AST expostas via MCP para consultas ao grafo de símbolos sem leitura de arquivos inteiros. Configurável por projeto:

- **[Serena](https://github.com/oraios/serena)** — LSP + MCP; `find_symbol`, `find_referencing_symbols`
- **[jCodeMunch](https://github.com/jgravelle/jcodemunch-mcp)** — recuperação por símbolo/byte-offset
- **[RepoMapper](https://github.com/pdavis68/RepoMapper)** — repo map com PageRank por importância de símbolo
- **[Scope](https://github.com/rynhardt-potgieter/scope)** — grafo de dependência SQLite, ~180 tokens por classe

**Redução típica: 70–95%** em buscas de símbolo único

---

## Estrutura de dados em tempo de execução

```
~/.ais-cage/
├── config.toml          # configurações globais
├── db.sqlite            # metadados de projetos e histórico de sessões
├── templates/           # templates de /init salvos pelo usuário
└── projects/
    └── <uuid>/
        ├── CLAUDE.md    # contexto gerado antes do /init
        └── <código gerado pelo agente>
```

---

## Desenvolvimento

```bash
make build        # build de desenvolvimento
make test         # testes unitários (135 testes)
make test-int     # testes de integração Docker (requer daemon ativo)
make lint         # clippy --deny warnings
make fmt          # formata com rustfmt
make fmt-check    # verifica formatação (usado em CI)
make check        # cargo check sem compilar
```

### Build para múltiplas plataformas

```bash
make cross-build
# compila para: x86_64-linux, aarch64-darwin, x86_64-windows
# requer: cargo install cross
```

### Executar um teste específico

```bash
make test-one T=buffer_push_chunked_lines
```

---

## Arquitetura

A documentação arquitetural completa está em [architecture.md](architecture.md).

Módulos principais da crate `cage`:

| Módulo | Responsabilidade |
|---|---|
| `cage::runtime` | Ciclo de vida dos containers Docker |
| `cage::terminal` | Conexão PTY, forwarding de I/O |
| `cage::projects` | CRUD de projetos, templates CLAUDE.md, SQLite |
| `cage::auth` | Credenciais via keyring, múltiplos perfis |
| `cage::ui` | Layout TUI, sidebar, terminal, paleta de comandos |
| `cage::config` | Configuração global (`~/.ais-cage/config.toml`) |
| `cage::app` | Orquestrador central, buffer PTY, wizard de criação |

---

## Plataformas suportadas

| Plataforma | Target Rust |
|---|---|
| Linux (x86_64) | `x86_64-unknown-linux-gnu` |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| Windows (x86_64) | `x86_64-pc-windows-msvc` |

---

## Licença

MIT
