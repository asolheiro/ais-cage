CARGO     := $(shell command -v cargo 2>/dev/null || echo "$$HOME/.cargo/bin/cargo")
BIN       := ais-cage
RELEASE   := target/release/$(BIN)
DEBUG     := target/debug/$(BIN)
TARGETS   := x86_64-unknown-linux-gnu aarch64-apple-darwin x86_64-pc-windows-msvc

.DEFAULT_GOAL := help

# ── Ajuda ──────────────────────────────────────────────────────────────────────

.PHONY: help
help:
	@echo "Uso: make <target>"
	@echo ""
	@echo "  Desenvolvimento"
	@echo "    build          Compila o projeto em modo debug"
	@echo "    release        Compila o projeto em modo release (otimizado)"
	@echo "    run            Executa o binário em modo debug"
	@echo "    run-release    Executa o binário em modo release"
	@echo "    watch          Recompila e executa ao detectar mudanças (requer cargo-watch)"
	@echo ""
	@echo "  Qualidade"
	@echo "    test           Roda todos os testes unitários"
	@echo "    test-int       Roda testes de integração Docker (requer daemon)"
	@echo "    test-all       Roda unitários + integração"
	@echo "    test-one T=    Roda um teste específico: make test-one T=buffer::tests::push_single_line"
	@echo "    lint           Roda clippy com --deny warnings"
	@echo "    fmt            Formata o código com rustfmt"
	@echo "    fmt-check      Verifica formatação sem modificar arquivos"
	@echo "    check          Verifica compilação sem gerar binário"
	@echo ""
	@echo "  Configuração"
	@echo "    config-init    Gera ~/.ais-cage/config.toml padrão"
	@echo "    config-show    Exibe o config.toml atual"
	@echo "    config-alpine  Configura imagem alpine para testes locais"
	@echo "    config-claude  Restaura imagem padrão do Claude Code"
	@echo ""
	@echo "  Docker"
	@echo "    docker-check   Verifica se o daemon Docker está respondendo"
	@echo "    docker-pull    Faz pull da imagem Claude Code"
	@echo "    docker-clean   Remove containers ais-cage parados"
	@echo ""
	@echo "  Distribuição"
	@echo "    install        Instala o binário em ~/.cargo/bin"
	@echo "    uninstall      Remove o binário de ~/.cargo/bin"
	@echo "    cross-build    Compila para os três targets (requer cross)"
	@echo ""
	@echo "  Manutenção"
	@echo "    clean          Remove artefatos de build"
	@echo "    clean-data     Remove ~/.ais-cage (projetos, banco e config)"
	@echo "    deps-update    Atualiza dependências no Cargo.lock"
	@echo "    deps-audit     Audita dependências em busca de vulnerabilidades"

# ── Desenvolvimento ────────────────────────────────────────────────────────────

.PHONY: build
build:
	$(CARGO) build

.PHONY: release
release:
	$(CARGO) build --release

.PHONY: run
run:
	RUST_LOG=info $(CARGO) run

.PHONY: run-release
run-release: release
	RUST_LOG=info ./$(RELEASE)

.PHONY: watch
watch:
	$(CARGO) watch -x run

# ── Qualidade ──────────────────────────────────────────────────────────────────

.PHONY: test
test:
	$(CARGO) test

.PHONY: test-int
test-int:
	$(CARGO) test -- --ignored

.PHONY: test-all
test-all:
	$(CARGO) test
	$(CARGO) test -- --ignored

.PHONY: test-one
test-one:
	$(CARGO) test $(T) -- --nocapture

.PHONY: lint
lint:
	$(CARGO) clippy --all-targets -- -D warnings

.PHONY: fmt
fmt:
	$(CARGO) fmt

.PHONY: fmt-check
fmt-check:
	$(CARGO) fmt -- --check

.PHONY: check
check:
	$(CARGO) check

# ── Configuração ───────────────────────────────────────────────────────────────

CONFIG_PATH := $(HOME)/.ais-cage/config.toml

.PHONY: config-init
config-init:
	@mkdir -p $(HOME)/.ais-cage
	@if [ -f $(CONFIG_PATH) ]; then \
		echo "config.toml já existe em $(CONFIG_PATH)"; \
	else \
		printf '[docker]\nimage = "ghcr.io/anthropics/claude-code:latest"\ncmd = ["claude", "--no-update-notifier"]\nworkspace_path = "/workspace"\nrestart_policy = "on-failure"\n\n[ui]\nlanguage = "pt-BR"\npty_buffer_lines = 10000\n' > $(CONFIG_PATH); \
		echo "config.toml criado em $(CONFIG_PATH)"; \
	fi

.PHONY: config-show
config-show:
	@cat $(CONFIG_PATH) 2>/dev/null || echo "config.toml não encontrado. Execute: make config-init"

.PHONY: config-alpine
config-alpine:
	@mkdir -p $(HOME)/.ais-cage
	@printf '[docker]\nimage = "alpine:latest"\ncmd = ["sh"]\nworkspace_path = "/workspace"\nrestart_policy = "no"\n\n[ui]\nlanguage = "pt-BR"\npty_buffer_lines = 10000\n' > $(CONFIG_PATH)
	@echo "Configurado para usar alpine:latest"

.PHONY: config-claude
config-claude:
	@mkdir -p $(HOME)/.ais-cage
	@printf '[docker]\nimage = "ghcr.io/anthropics/claude-code:latest"\ncmd = ["claude", "--no-update-notifier"]\nworkspace_path = "/workspace"\nrestart_policy = "on-failure"\n\n[ui]\nlanguage = "pt-BR"\npty_buffer_lines = 10000\n' > $(CONFIG_PATH)
	@echo "Configurado para usar ghcr.io/anthropics/claude-code:latest"

# ── Docker ─────────────────────────────────────────────────────────────────────

.PHONY: docker-check
docker-check:
	@docker info --format 'Docker {{.ServerVersion}} OK' 2>/dev/null || \
		(echo "Docker daemon não está respondendo. Inicie o Docker Desktop e tente novamente." && exit 1)

.PHONY: docker-pull
docker-pull: docker-check
	docker pull ghcr.io/anthropics/claude-code:latest

.PHONY: docker-clean
docker-clean:
	@docker ps -a --filter "name=ais-cage-" --format "{{.ID}}" | \
		xargs -r docker rm -f && echo "Containers ais-cage removidos" || echo "Nenhum container ais-cage encontrado"

# ── Distribuição ───────────────────────────────────────────────────────────────

.PHONY: install
install:
	$(CARGO) install --path .

.PHONY: uninstall
uninstall:
	$(CARGO) uninstall $(BIN)

.PHONY: cross-build
cross-build:
	@command -v cross >/dev/null 2>&1 || (echo "Instale cross: cargo install cross" && exit 1)
	@for target in $(TARGETS); do \
		echo "Compilando para $$target..."; \
		cross build --release --target $$target; \
	done
	@echo "Binários em target/<target>/release/$(BIN)"

# ── Manutenção ─────────────────────────────────────────────────────────────────

.PHONY: clean
clean:
	$(CARGO) clean

.PHONY: clean-data
clean-data:
	@echo "ATENÇÃO: isso apagará todos os projetos, banco de dados e configurações em ~/.ais-cage"
	@read -p "Confirmar? [s/N] " ans && [ "$$ans" = "s" ] || exit 1
	rm -rf $(HOME)/.ais-cage
	@echo "~/.ais-cage removido."

.PHONY: deps-update
deps-update:
	$(CARGO) update

.PHONY: deps-audit
deps-audit:
	@command -v cargo-audit >/dev/null 2>&1 || (echo "Instale: cargo install cargo-audit" && exit 1)
	$(CARGO) audit
