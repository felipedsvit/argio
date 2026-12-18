# Tarefas do ArgIO. `make help` lista os alvos. Comandos seguem CLAUDE.md.
# Ferramentas opcionais (cargo-audit, cargo-deny...) não são instaladas aqui:
# o alvo avisa o comando de instalação e para.

CARGO        ?= cargo
LOCKED       := --locked
CORE_CRATES  := -p argio-domain -p argio-catalog -p argio-simulation -p argio-storage -p argio-app -p argio-tools -p argio-cli
SEED         ?= docs/exemplos/selo.aio
TARGET       ?= aio
MAXLEN       ?= 16384
SECS         ?= 60
ID           ?=
CRATE        ?=
LOGDIR       ?= target/make

.DEFAULT_GOAL := help
.PHONY: help check-tools fmt fmt-fix lint test test-app test-crate test-ca test-doc \
        cross cross-update cli-demo fuzz-build fuzz bench \
        audit deny vet geiger bloat llvm-lines flamegraph miri gates \
        fmt-q lint-q test-q test-crate-q test-ca-q cross-q fuzz-q gates-q

# Versões silenciosas: sucesso vira uma linha; falha mostra as linhas úteis e o log.
# Use estas em automação e pelo assistente. Saída completa fica em $(LOGDIR)/<rótulo>.log.
# $(1) rótulo do log, $(2) comando. Para no primeiro erro, como o make normal.
define quiet
	@mkdir -p $(LOGDIR); \
	$(2) > $(LOGDIR)/$(1).log 2>&1; rc=$$?; \
	if [ $$rc -eq 0 ]; then \
	  echo "ok $(1)"; \
	  grep -h '^test result' $(LOGDIR)/$(1).log | awk '{p+=$$4; f+=$$6; n++} END {if (n) printf "  %d passaram, %d falharam\n", p, f}'; \
	else \
	  echo "FALHA $(1) (log: $(LOGDIR)/$(1).log)"; \
	  grep -E 'FAILED$$|panicked|^error|^warning: unused|^  (left|right):|^failures:|-->' $(LOGDIR)/$(1).log | head -n 40; \
	  exit 1; \
	fi
endef

help: ## lista os alvos
	@grep -E '^[a-zA-Z_-]+:.*## ' $(MAKEFILE_LIST) | sed -E 's/:.*## /	/' | column -t -s "$$(printf '	')"

check-tools: ## mostra quais ferramentas opcionais estão instaladas
	@for t in cargo-audit cargo-deny cargo-vet cargo-geiger cargo-bloat cargo-llvm-lines cargo-flamegraph cargo-fuzz hyperfine; do \
	  if command -v $$t >/dev/null 2>&1; then echo "ok     $$t"; else echo "falta  $$t"; fi; \
	done
	@cargo +nightly miri --version >/dev/null 2>&1 && echo "ok     miri (nightly)" || echo "falta  miri (rustup +nightly component add miri)"

# --- Qualidade (CLAUDE.md) ---------------------------------------------------

fmt: ## checa formatação sem alterar
	$(CARGO) fmt --all -- --check

fmt-fix: ## aplica formatação
	$(CARGO) fmt --all

lint: ## clippy do workspace; aviso vira erro
	$(CARGO) clippy --all-targets --all-features $(LOCKED) -- -D warnings

# --- Testes -------------------------------------------------------------------

test: ## suíte inteira; a da janela leva ~12 min
	$(CARGO) test --workspace $(LOCKED) --no-fail-fast

test-app: ## só o crate de aplicação
	$(CARGO) test $(LOCKED) -p argio-app

test-crate: ## um crate: make test-crate CRATE=argio-simulation
	@test -n "$(CRATE)" || { echo "uso: make test-crate CRATE=argio-simulation"; exit 1; }
	$(CARGO) test $(LOCKED) -p $(CRATE)

test-ca: ## um cenário de aceite: make test-ca ID=ca_62
	@test -n "$(ID)" || { echo "uso: make test-ca ID=ca_62"; exit 1; }
	$(CARGO) test $(LOCKED) -p argio-app --test acceptance $(ID)

test-doc: ## traceabilidade PRD/testes e links dos documentos
	$(CARGO) test $(LOCKED) -p argio-tools --test traceability

# --- Compilação para outros alvos ---------------------------------------------

cross: ## clippy para Windows MSVC e macOS nos crates centrais (CLAUDE.md)
	$(CARGO) clippy $(LOCKED) --target x86_64-pc-windows-msvc $(CORE_CRATES) --all-targets -- -D warnings
	$(CARGO) clippy $(LOCKED) --target aarch64-apple-darwin $(CORE_CRATES) --all-targets -- -D warnings

cross-update: ## clippy de argio-update para Windows GNU (precisa de cmake e C)
	$(CARGO) clippy $(LOCKED) -p argio-update --all-targets --target x86_64-pc-windows-gnu -- -D warnings

cli-demo: ## simula o selo pela linha de comando
	$(CARGO) run $(LOCKED) -q -p argio-cli -- simulate docs/exemplos/selo.aio S1 - S0

# --- Fuzz e medidas -----------------------------------------------------------

fuzz-build: ## compila os alvos de fuzz (fora do workspace)
	$(CARGO) fuzz build -s none

fuzz: ## um alvo: make fuzz TARGET=aio SECS=60 (update: SEED=fuzz/seeds/update.json MAXLEN=131072)
	$(CARGO) fuzz run -s none $(TARGET) -- -seed_inputs=$(SEED) -max_len=$(MAXLEN) -timeout=10 -max_total_time=$(SECS)

bench: ## medidas no projeto de referência (criterion)
	$(CARGO) bench $(LOCKED) -p argio-app

# --- Cadeia de suprimentos e análise (opcionais, pedem instalação) ----------

audit: ## avisos RustSec no Cargo.lock (precisa de rede)
	@command -v cargo-audit >/dev/null 2>&1 || { echo "falta cargo-audit: cargo install cargo-audit --locked"; exit 1; }
	cargo audit

deny: ## deny.toml: licenças, proibidos, duplicados, fontes
	@command -v cargo-deny >/dev/null 2>&1 || { echo "falta cargo-deny: cargo install cargo-deny --locked"; exit 1; }
	cargo deny check

vet: ## auditorias de dependências (exige supply-chain/ configurado)
	@command -v cargo-vet >/dev/null 2>&1 || { echo "falta cargo-vet: cargo install cargo-vet --locked"; exit 1; }
	cargo vet

geiger: ## uso de unsafe na árvore de dependências
	@command -v cargo-geiger >/dev/null 2>&1 || { echo "falta cargo-geiger: cargo install cargo-geiger --locked"; exit 1; }
	cargo geiger

bloat: ## o que ocupa o binário da CLI (release)
	@command -v cargo-bloat >/dev/null 2>&1 || { echo "falta cargo-bloat: cargo install cargo-bloat --locked"; exit 1; }
	$(CARGO) bloat --release -p argio-cli --crates

llvm-lines: ## linhas LLVM por função genérica
	@command -v cargo-llvm-lines >/dev/null 2>&1 || { echo "falta cargo-llvm-lines: cargo install cargo-llvm-lines --locked"; exit 1; }
	$(CARGO) llvm-lines -p argio-app | cut -c1-160 | head -n 30

flamegraph: ## flame graph da CLI em release (precisa de perf)
	@command -v cargo-flamegraph >/dev/null 2>&1 || { echo "falta cargo-flamegraph: cargo install flamegraph --locked"; exit 1; }
	cargo flamegraph --release -p argio-cli -- simulate docs/exemplos/selo.aio S1 - S0

miri: ## Miri no núcleo de domínio (nightly). O projeto proíbe unsafe, então pouco se ganha
	cargo +nightly miri test -p argio-domain --lib

# --- Conjunto antes de commit -------------------------------------------------

gates: fmt lint test cross ## fmt, clippy, suíte e clippy cruzado

# --- Silenciosos (economizam saída; ver `quiet` acima) ----------------------

fmt-q: ## fmt, em silêncio
	$(call quiet,fmt,$(CARGO) fmt --all -- --check)

lint-q: ## clippy, em silêncio
	$(call quiet,lint,$(CARGO) clippy --all-targets --all-features $(LOCKED) -- -D warnings)

test-q: ## suíte inteira, em silêncio
	$(call quiet,test,$(CARGO) test --workspace $(LOCKED) --no-fail-fast)

test-crate-q: ## um crate, em silêncio: make test-crate-q CRATE=argio-simulation
	@test -n "$(CRATE)" || { echo "uso: make test-crate-q CRATE=argio-simulation"; exit 1; }
	$(call quiet,crate-$(CRATE),$(CARGO) test $(LOCKED) -p $(CRATE))

test-ca-q: ## um cenário, em silêncio: make test-ca-q ID=ca_62
	@test -n "$(ID)" || { echo "uso: make test-ca-q ID=ca_62"; exit 1; }
	$(call quiet,ca-$(ID),$(CARGO) test $(LOCKED) -p argio-app --test acceptance $(ID))

cross-q: ## clippy cruzado, em silêncio
	$(call quiet,cross,$(CARGO) clippy $(LOCKED) --target x86_64-pc-windows-msvc $(CORE_CRATES) --all-targets -- -D warnings && $(CARGO) clippy $(LOCKED) --target aarch64-apple-darwin $(CORE_CRATES) --all-targets -- -D warnings)

fuzz-q: ## fuzz de um alvo, em silêncio: make fuzz-q TARGET=aio SECS=60
	$(call quiet,fuzz-$(TARGET),$(CARGO) fuzz run -s none $(TARGET) -- -seed_inputs=$(SEED) -max_len=$(MAXLEN) -timeout=10 -max_total_time=$(SECS))
	@tail -n 1 $(LOGDIR)/fuzz-$(TARGET).log

gates-q: fmt-q lint-q test-q cross-q ## o conjunto antes de commit, em silêncio
