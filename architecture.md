# AIs-Cage — Architecture

> Terminal encapsulado em Rust para execução controlada do Claude Code CLI, com gerenciamento de projetos, persistência e otimização agressiva de tokens.

---

## Visão geral

AIs-Cage é uma aplicação de linha de comando escrita em Rust que encapsula o Claude Code CLI dentro de containers Docker isolados por projeto. O objetivo central é oferecer uma experiência de desenvolvimento assistida por IA que seja reproduzível, persistente e econômica no consumo de tokens — combinando gerenciamento de sessões, autenticação persistente e três camadas complementares de compressão de contexto.

A aplicação expõe uma interface TUI (Terminal User Interface) interativa através da qual o usuário navega entre projetos, inicia novas sessões e interage diretamente com o Claude Code via pseudo-terminal (PTY).

---

## Stack tecnológica

| Componente | Tecnologia |
|---|---|
| Linguagem principal | Rust (edição 2021) |
| Interface TUI | `ratatui` + `crossterm` |
| PTY (pseudo-terminal) | `portable-pty` (WezTerm) |
| Gerenciamento de containers | `bollard` (Docker Engine API via HTTP) |
| Armazenamento de credenciais | `keyring` (integra com keychain do SO) |
| Persistência de metadados | SQLite via `rusqlite` |
| Indexação de código (Camada 3) | tree-sitter + SQLite (via ferramentas externas) |

---

## Módulos da aplicação

### 1. Container Runtime (`cage::runtime`)

Responsável pelo ciclo de vida completo dos containers Docker.

- Sobe um container com a imagem oficial do Claude Code CLI
- Cria e monta um **volume persistente** apontado para o diretório do projeto no host, garantindo que o código gerado seja visível localmente e sobreviva ao encerramento do container
- Injeta as credenciais do usuário (token de API) via variáveis de ambiente no container
- Expõe um socket PTY para que o módulo de terminal possa se conectar à sessão interativa
- Gerencia reinicialização automática de containers em caso de falha

```
host filesystem
└── ~/.ais-cage/
    └── projects/
        └── <project-id>/          ← volume montado no container
            ├── CLAUDE.md
            └── src/
```

### 2. Terminal Interativo (`cage::terminal`)

Fornece um pseudo-terminal completo para interação com a CLI do Claude Code.

- Abre um PTY via `portable-pty` conectado ao processo do container
- Renderiza a saída do terminal em tempo real dentro do painel TUI
- Passa input do usuário diretamente para o processo, preservando todos os atalhos e comandos nativos do Claude Code
- Suporta os comandos internos do Claude Code sem modificação: `/init`, `/usage`, `/compact`, `/clear`, `/help` e demais comandos expostos pela CLI

### 3. Gerenciador de Projetos (`cage::projects`)

Controla o ciclo de vida dos projetos criados pela aplicação.

- Cada projeto corresponde a um diretório isolado com seu próprio container, volume e configuração
- **Iniciar um novo projeto** executa automaticamente `/init` no container e cria um `CLAUDE.md` a partir do template configurado
- A interface TUI permite navegar entre projetos ativos, pausados e arquivados
- Metadados (nome, caminho, datas, tokens consumidos) são persistidos em SQLite local

#### Template de `/init`

Ao criar um novo projeto, o AIs-Cage exibe um assistente de startup na TUI que coleta informações estruturadas do usuário antes de disparar o `/init`. O objetivo é que o Claude Code já entre na primeira sessão com contexto suficiente para trabalhar sem prompts exploratórios de aquecimento — reduzindo o consumo de tokens nas interações iniciais e acelerando a convergência para código útil.

O assistente guia o usuário por um formulário simples com os seguintes campos:

| Campo | Descrição |
|---|---|
| Nome do projeto | Identificador legível para navegação na TUI |
| Objetivo principal | Descrição curta do que o projeto deve fazer (1–3 frases) |
| Stack / linguagem | Determina qual servidor LSP será provisionado |
| Restrições e convenções | Padrões de código, libs proibidas, estilo preferido |
| Ponto de partida | Repositório existente, projeto do zero ou scaffold de template |
| Ferramentas externas | APIs, bancos de dados, serviços que o agente deve conhecer |

Essas informações são interpoladas em um `CLAUDE.md` inicial com estrutura padronizada:

```markdown
# <Nome do projeto>

## Objetivo
<Objetivo principal informado pelo usuário>

## Stack
<Linguagem, frameworks e ferramentas principais>

## Convenções
<Restrições e padrões de código>

## Contexto externo
<APIs, serviços e dependências relevantes>

## Estado atual
Projeto iniciado em <data>. Ponto de partida: <zero / repositório existente>.
```

O template é renderizado localmente antes de ser escrito no volume do container, garantindo que o `/init` do Claude Code receba um `CLAUDE.md` já populado — não um arquivo em branco. Templates customizados podem ser salvos pelo usuário e reutilizados em projetos futuros (ver backlog B-04).

### 4. Autenticação e Credenciais (`cage::auth`)

Armazena e gerencia dados de conexão do usuário de forma segura.

- Login, token de API e configurações de sessão são armazenados via `keyring`, integrando com o Keychain do macOS, GNOME Keyring no Linux ou Windows Credential Manager
- As credenciais são injetadas nos containers em tempo de execução, sem serem escritas em disco em texto plano
- Suporte a múltiplas contas/perfis de autenticação

### 5. Interface TUI (`cage::ui`)

Interface de usuário no terminal construída com `ratatui`.

- **Painel lateral**: lista de projetos com status (ativo, pausado, novo)
- **Painel principal**: terminal interativo conectado à sessão Claude Code ativa
- **Barra de status**: uso de tokens da sessão atual, nome do projeto, status do container
- **Paleta de comandos**: atalhos rápidos para `/compact`, `/usage`, novo projeto, trocar projeto

---

## Camadas de otimização de tokens

A arquitetura emprega três camadas complementares para reduzir o consumo da janela de contexto do modelo. Elas atuam em momentos distintos do fluxo de interação.

### Camada 1 — RTK: Rust Token Killer

**Integração**: [`github.com/rtk-ai/rtk`](https://github.com/rtk-ai/rtk)  
**Redução típica**: 60–90% na saída de comandos CLI

Proxy CLI transparente que se conecta ao shell dentro do container. Cada comando executado pelo agente (`git status`, `cargo build`, `go test`, etc.) tem sua saída comprimida antes de atingir a janela de contexto. A integração é nativa — o AIs-Cage configura o RTK automaticamente no ambiente do container na inicialização do projeto.

O RTK não modifica o comportamento dos comandos, apenas compacta a representação textual da saída para o modelo.

### Camada 2 — LSP via MCP

**Redução típica**: 90–95% comparado a buscas por grep

Em vez de o agente varrer arquivos inteiros para encontrar referências, definições ou diagnósticos, ele consulta um Language Server que já tem o código indexado — a mesma tecnologia que alimenta o "go to definition" do VS Code.

O AIs-Cage provisiona automaticamente o servidor de linguagem adequado para a stack do projeto e o expõe ao Claude Code via MCP:

| Linguagem | Servidor |
|---|---|
| Python | `pyright` |
| Go | `gopls` |
| Rust | `rust-analyzer` |
| TypeScript / JavaScript | `tsserver` |
| Java | `jdtls` |

Benefícios diretos na sessão:
- `"Onde está a definição de authenticate?"` → resultado em ~50ms, sem varrer centenas de arquivos
- `"O que chama processPayment?"` → hierarquia de chamadas estruturada
- Diagnósticos automáticos após cada edição (erros de tipo detectados imediatamente, não 10 prompts depois)

### Camada 3 — Inteligência estrutural de código

**Redução típica**: 70–95% em buscas de símbolo único  
**Abordagem**: indexação AST + grafo de dependências

Ferramentas de indexação simbólica que permitem ao agente consultar símbolos, dependências e grafos de chamada sem ler arquivos inteiros. Configurável por projeto. Ferramentas suportadas:

**Serena** — [`github.com/oraios/serena`](https://github.com/oraios/serena)  
Servidor MCP com suporte a LSP. Oferece ferramentas tipo IDE: `find_symbol`, `find_referencing_symbols`, `insert_after_symbol`. Suporta Python, TypeScript, Go, Java, Rust. Opção mais madura.

**jCodeMunch** — [`github.com/jgravelle/jcodemunch-mcp`](https://github.com/jgravelle/jcodemunch-mcp)  
Servidor MCP baseado em tree-sitter. Recuperação focada em símbolos por ID com busca por byte-offset. Indicado para repositórios grandes onde até um mapa de repositório fica caro.

**RepoMapper** — [`github.com/pdavis68/RepoMapper`](https://github.com/pdavis68/RepoMapper)  
Servidor MCP independente baseado no conceito de repo map do Aider. Análise tree-sitter + PageRank para classificar símbolos por importância e encaixá-los dentro de um orçamento de tokens. Útil para orientação inicial em repositórios desconhecidos.

**Scope** — [`github.com/rynhardt-potgieter/scope`](https://github.com/rynhardt-potgieter/scope)  
CLI baseado em tree-sitter com grafo de dependência em SQLite. `scope sketch ClassName` retorna ~180 tokens de estrutura em vez de ler um arquivo fonte de 6000 tokens. Estágio inicial (TypeScript e C#).

### Como as camadas se empilham

```
Prompt do usuário
      │
      ▼
┌─────────────────────────────────────┐
│  Camada 3: Inteligência de código   │  ← consulta símbolos sem ler arquivos
│  (Serena / jCodeMunch / Scope)      │
└────────────────┬────────────────────┘
                 │
      ▼
┌─────────────────────────────────────┐
│  Camada 2: LSP via MCP              │  ← navega referências estruturalmente
│  (rust-analyzer, gopls, pyright...) │
└────────────────┬────────────────────┘
                 │
      ▼
┌─────────────────────────────────────┐
│  Camada 1: RTK                      │  ← comprime saída de comandos CLI
│  (Rust Token Killer proxy)          │
└────────────────┬────────────────────┘
                 │
      ▼
  Janela de contexto do Claude Code
```

---

## Fluxo de inicialização de um novo projeto

```
1. Usuário seleciona "Novo projeto" na TUI
2. Assistente de startup exibe formulário de template (objetivo, stack, convenções, etc.)
3. cage::projects cria diretório em ~/.ais-cage/projects/<uuid>/
4. CLAUDE.md é gerado localmente a partir das respostas do template e escrito no diretório
5. cage::runtime sobe container Docker com volume montado nesse diretório
6. RTK é configurado no ambiente do container
7. Servidor LSP adequado é provisionado e conectado via MCP
8. Ferramenta de Camada 3 indexa o diretório (se não vazio)
9. /init é executado no Claude Code — que já encontra o CLAUDE.md populado
10. cage::terminal conecta PTY e renderiza a sessão na TUI
```

---

## Estrutura de diretórios da aplicação

```
~/.ais-cage/
├── config.toml              ← configurações globais (tema, shortcuts, layer 3 padrão)
├── db.sqlite                ← metadados de projetos e histórico de sessões
├── templates/               ← templates de /init salvos pelo usuário
│   ├── default.toml         ← template padrão (campos em branco)
│   ├── rust-cli.toml        ← exemplo: projeto CLI em Rust
│   └── api-python.toml      ← exemplo: API REST em Python
└── projects/
    └── <project-id>/
        ├── .ais-cage.json   ← metadados do projeto (nome, stack, layers ativas, template usado)
        ├── CLAUDE.md        ← contexto do projeto para o Claude Code
        └── <código gerado pelo agente>
```

---

## Metas de desempenho

| Métrica | Meta |
|---|---|
| Redução de tokens via RTK | 60–90% (típico: ~70%) |
| Redução via LSP vs grep | 90–95% |
| Interrupções por limite de contexto | ≤ 5× por dia em uso intensivo |
| Sessões simultâneas suportadas | ≥ 3 (backlog) |
| Tempo de cold start de container | < 5s |

---

## Backlog

### B-01 — Painel de uso de tokens por sessão
Exibir consumo acumulado por projeto na barra de status da TUI, com alertas visuais de proximidade ao limite da janela de contexto. Incluir histórico de consumo por sessão em SQLite.

### B-02 — Modo `/compact` automático
Monitorar o uso de tokens em tempo real e acionar compactação de contexto automaticamente quando o uso ultrapassar um limiar configurável pelo usuário (ex.: 80% da janela). Notificar o usuário antes de executar.

### B-03 — Sessões paralelas
Gerenciar múltiplas instâncias de container Claude Code simultaneamente, com alternância de sessão via atalho de teclado na TUI. Inspirado no workflow documentado de 3 sessões simultâneas para maximizar throughput dentro do limite de tokens.

### B-04 — Templates de CLAUDE.md
Biblioteca de templates pré-configurados por linguagem e stack (Rust, Python, Go, TypeScript, etc.) para acelerar o `/init` de novos projetos. Templates customizados podem ser salvos localmente e reutilizados.

### B-05 — Histórico de comandos e replay de sessões
Log persistente de prompts, comandos emitidos e tokens consumidos por interação. Interface para revisar sessões anteriores e entender o padrão de uso de contexto ao longo do tempo.

### B-06 — Integração com Aider RepoMap
Incorporar o mapa de repositório do Aider como opção de Camada 3 para projetos sem suporte a tree-sitter nas ferramentas principais. Usa a mesma abordagem tree-sitter + PageRank que inspirou o RepoMapper, com suporte nativo no Aider.

### B-07 — Exportar projeto como bundle
Empacotar o diretório do projeto, `CLAUDE.md`, configurações de MCP e metadados em um arquivo portável (`.cage` ou `.tar.zst`) para migração entre máquinas ou compartilhamento de contexto entre desenvolvedores.

### B-08 — Seleção dinâmica de ferramenta de Camada 3
Interface na TUI para trocar a ferramenta de inteligência de código ativa sem reiniciar o container. Benchmark integrado (comparando tokens consumidos com/sem cada ferramenta) para ajudar o usuário a escolher a melhor opção para seu repositório.

---

*AIs-Cage · escrito em Rust · containerizado via Docker · TUI nativo*
