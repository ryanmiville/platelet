.PHONY: help rust-build rust-test rust-check rust-oracle macos-build run validate clean

help:
	@printf "RyMi Notes commands:\n"
	@printf "  make rust-build   Build Rust core dylib\n"
	@printf "  make rust-test    Run Rust core tests\n"
	@printf "  make rust-check   Run Rust core checks (fmt+clippy+test)\n"
	@printf "  make rust-oracle  Run Neovim differential cases\n"
	@printf "  make macos-build  Build Swift macOS app\n"
	@printf "  make run          Launch macOS app\n"
	@printf "  make validate     Build + test full project\n"
	@printf "  make clean        Clean Rust + Swift build artifacts\n"

rust-build:
	cargo build --manifest-path rust-core/Cargo.toml

rust-test:
	cargo test --manifest-path rust-core/Cargo.toml

rust-check:
	cargo fmt --manifest-path rust-core/Cargo.toml --check
	cargo clippy --manifest-path rust-core/Cargo.toml --all-targets -- -D warnings
	cargo test --manifest-path rust-core/Cargo.toml

rust-oracle:
	cargo run --manifest-path rust-core/Cargo.toml --features oracle-neovim --bin vim_oracle -- rust-core/oracle_cases

macos-build: rust-build
	swift build --package-path macos

run: rust-build
	swift run --package-path macos RyMiNotesApp

validate: rust-test macos-build

clean:
	cargo clean --manifest-path rust-core/Cargo.toml
	swift package --package-path macos clean
