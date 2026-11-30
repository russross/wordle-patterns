.PHONY: wasm cli clean

wasm:	cli
	cargo build --release --lib --target wasm32-unknown-unknown
	cp target/wasm32-unknown-unknown/release/wordle_patterns.wasm solver.wasm

cli:
	cargo build --release

clean:
	cargo clean
