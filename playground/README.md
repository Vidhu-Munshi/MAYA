# MAYA Browser Playground (WebAssembly)

Build `maya.wasm` with zero external crates:

```bash
rustup target add wasm32-unknown-unknown
cargo build --release --lib --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/maya.wasm playground/maya.wasm
```

Serve `playground/` over HTTP (browsers block `fetch()` from `file://`):

```bash
python -m http.server 8000 --directory playground
```

Open `http://localhost:8000` in your browser.
