# Install the wasm32-unknown-unknown target for the selected Cargo toolchain.
# Cargo tracks Rust modules, embedded dictionaries, and compiler settings.
.PHONY: wasm
wasm:
	cargo build --release --lib --target wasm32-unknown-unknown
	cp target/wasm32-unknown-unknown/release/wordle_patterns.wasm solver.wasm
