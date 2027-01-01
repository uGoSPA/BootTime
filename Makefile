.DEFAULT_GOAL := help

DESKTOP_DIR := apps/desktop
TAURI_MANIFEST := $(DESKTOP_DIR)/src-tauri/Cargo.toml
CARGO ?= cargo
PNPM ?= pnpm

# Detect whether we are in a POSIX environment (Linux/macOS/WSL/Git Bash/MSYS2)
# vs native Windows (PowerShell/cmd.exe). On Windows, GNU Make defaults $(SHELL)
# to sh.exe even when no POSIX shell or rm.exe is in PATH, so only treat
# Windows as POSIX when running inside MSYS2/Git Bash (MSYSTEM set).
ifeq ($(OS),Windows_NT)
  IS_WINDOWS := 1
  ifneq ($(MSYSTEM),)
    POSIX_SHELL := 1
  else
    POSIX_SHELL := 0
  endif
else
  IS_WINDOWS := 0
  POSIX_SHELL := 1
endif

ifeq ($(POSIX_SHELL),1)
  RM_PATHS = rm -rf $(1)
else
  RM_PATHS = powershell -NoProfile -Command "$(foreach p,$(1),if (Test-Path -LiteralPath '$(p)') { Remove-Item -LiteralPath '$(p)' -Recurse -Force };)"
endif

.PHONY: help \
	install-ui dev-ui dev \
	build build-cli build-ui build-desktop \
	fmt fmt-check clippy clippy-tauri typecheck check \
	test test-rust test-tauri test-ui ci \
	clean clean-rust clean-ui distclean

help: ## Show available targets
	@echo "BootTime developer commands:"
	@echo "  make install-ui    Install desktop frontend dependencies (pnpm --frozen-lockfile)"
	@echo "  make dev-ui        Start Vite dev server in browser Demo Mode"
	@echo "  make dev           Start Tauri desktop app in dev mode"
	@echo "  make build         Build release CLI + standalone desktop BootTime.exe"
	@echo "  make build-cli     Build release boottime CLI binary"
	@echo "  make build-ui      Build desktop frontend bundle (apps/desktop/dist)"
	@echo "  make build-desktop Build standalone release BootTime.exe (with embedded UI)"
	@echo "  make fmt           Format Rust workspace and Tauri desktop crate"
	@echo "  make fmt-check     Check Rust formatting without modifying files"
	@echo "  make clippy        Run Clippy (-D warnings) on workspace (+ Tauri on Windows)"
	@echo "  make typecheck     Run TypeScript typecheck for desktop frontend"
	@echo "  make check         Run fmt-check + clippy + typecheck"
	@echo "  make test          Run Rust (+ Tauri on Windows) and frontend tests"
	@echo "  make test-rust     Run Rust unit/integration tests"
	@echo "  make test-ui       Run Vitest desktop frontend tests"
	@echo "  make ci            Run full local CI suite (fmt-check, clippy, test, typecheck, build-ui)"
	@echo "  make clean         Remove Rust/UI build artifacts (keeps apps/desktop/node_modules)"
	@echo "  make clean-rust    Clean Cargo target directories (workspace + Tauri)"
	@echo "  make clean-ui      Remove apps/desktop/dist"
	@echo "  make distclean     Run clean and also remove apps/desktop/node_modules"

install-ui: ## Install desktop frontend dependencies
	$(PNPM) --dir $(DESKTOP_DIR) install --frozen-lockfile

dev-ui: ## Start Vite dev server (browser Demo Mode)
	$(PNPM) --dir $(DESKTOP_DIR) run dev

dev: ## Start Tauri desktop app in dev mode
	$(PNPM) --dir $(DESKTOP_DIR) dlx @tauri-apps/cli@2 dev

build-cli: ## Build release CLI binary
	$(CARGO) build --release --package boottime-cli

build-ui: ## Build desktop frontend bundle
	$(PNPM) --dir $(DESKTOP_DIR) run build

build-desktop: build-ui ## Build standalone release BootTime.exe (embeds frontend dist)
	$(CARGO) build --release --manifest-path $(TAURI_MANIFEST) --features tauri/custom-protocol

build: build-cli build-desktop ## Build release CLI and standalone desktop app

fmt: ## Format Rust workspace and Tauri crate
	$(CARGO) fmt --all
	$(CARGO) fmt --manifest-path $(TAURI_MANIFEST)

fmt-check: ## Check Rust formatting
	$(CARGO) fmt --all --check
	$(CARGO) fmt --manifest-path $(TAURI_MANIFEST) --check

clippy-tauri: ## Run Clippy on Tauri desktop crate
	$(CARGO) clippy --manifest-path $(TAURI_MANIFEST) --all-targets -- -D warnings

clippy: ## Run Clippy with -D warnings
	$(CARGO) clippy --workspace --all-targets -- -D warnings
ifeq ($(IS_WINDOWS),1)
	$(CARGO) clippy --manifest-path $(TAURI_MANIFEST) --all-targets -- -D warnings
endif

typecheck: ## Run TypeScript typecheck
	$(PNPM) --dir $(DESKTOP_DIR) run typecheck

check: fmt-check clippy typecheck ## Run formatting, Clippy, and TypeScript checks

test-tauri: ## Run tests for Tauri desktop crate
	$(CARGO) test --manifest-path $(TAURI_MANIFEST)

test-rust: ## Run Rust tests for workspace (+ Tauri on Windows)
	$(CARGO) test --workspace
ifeq ($(IS_WINDOWS),1)
	$(CARGO) test --manifest-path $(TAURI_MANIFEST)
endif

test-ui: ## Run desktop frontend Vitest suite
	$(PNPM) --dir $(DESKTOP_DIR) test

test: test-rust test-ui ## Run all Rust and frontend tests

ci: fmt-check clippy test-rust typecheck test-ui build-ui ## Run full local CI verification

clean-rust: ## Clean Cargo target directories (workspace + Tauri)
	$(CARGO) clean
	$(CARGO) clean --manifest-path $(TAURI_MANIFEST)

clean-ui: ## Remove frontend dist output
	$(call RM_PATHS,$(DESKTOP_DIR)/dist)

clean: clean-rust clean-ui ## Remove build artifacts (keeps node_modules)
	$(call RM_PATHS,$(DESKTOP_DIR)/src-tauri/Cargo.lock $(DESKTOP_DIR)/src-tauri/gen $(DESKTOP_DIR)/src-tauri/boottime.exe $(DESKTOP_DIR)/src-tauri/bin)

distclean: clean ## Remove all build artifacts and node_modules
	$(call RM_PATHS,$(DESKTOP_DIR)/node_modules)
