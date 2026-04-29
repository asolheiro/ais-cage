# Feature: cage::projects

**Status:** Completo (camada de dados e templates)  
**Módulo:** `src/projects/`

## Subcomponentes

### `metadata` — Tipos de domínio

- `ProjectId`: newtype sobre `Uuid` com `FromStr` / `Display` / `Serialize`
- `ProjectStatus`: enum `Active | Paused | Archived` com roundtrip via `FromStr` / `Display`
- `Stack`: newtype sobre `String` para identificar a linguagem/framework do projeto
- `Project`: struct com todos os campos persistidos (id, name, goal, stack, status, path, timestamps, tokens)

### `template` — Geração de CLAUDE.md

- `TemplateField`: campo individual do formulário de startup (key + labels PT/EN + value)
- `InitTemplate`: conjunto de 6 campos padrão com método `render_claude_md()` que gera o Markdown
- Validação: falha com `ProjectError::InvalidTemplate` se `project_name` estiver vazio

### `db` — Persistência SQLite

- Schema WAL com tabela `projects`
- Funções: `open`, `insert`, `find_by_id`, `list_all`, `update_status`, `add_tokens`
- `add_tokens` usa `UPDATE ... SET tokens_consumed = tokens_consumed + ?` para acumulação segura

## Testes (22 total nesta sessão)

Todos os comportamentos cobertos por testes unitários antes da implementação (TDD):

- Roundtrip de `ProjectId` via `FromStr`
- Validação de formato UUID (36 chars, 4 hifens)
- Roundtrip de `ProjectStatus` para todos os variantes
- Rejeição de status desconhecido
- Defaults de `Project::new`
- Template com 6 campos
- Renderização contém todas as seções esperadas
- Falha sem `project_name`
- Insert + find roundtrip no SQLite in-memory
- `find_by_id` com ID inexistente retorna erro
- `list_all` com 0 e N projetos
- `update_status` altera corretamente e falha com ID inexistente
- `add_tokens` acumula corretamente
