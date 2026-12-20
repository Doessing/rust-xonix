# rust-xonix

The DOS classic Xonix, rebuilt in Rust + WebAssembly for mobile browsers.

- Pure Rust game logic (`src/game.rs`, unit-tested natively) renders into a
  pixel framebuffer (`src/lib.rs`); no wasm-bindgen, no engine.
- One inline HTML file + ~25 KB wasm. A service worker caches everything, so
  after the first visit it starts offline, instantly. Installable as a PWA.
- Controls: swipe (drag keeps steering), optional on-screen D-pad, arrows/WASD, P to pause.

```sh
rustup target add wasm32-unknown-unknown
cargo test
./build.sh                       # -> dist/
python3 -m http.server -d dist   # http://localhost:8000
```

Deploy: push to `main`; GitHub Actions builds and publishes to GitHub Pages.
Live at https://xonix.dossing.net (custom domain is set in repo Settings -> Pages;
GitHub ignores a `CNAME` file for workflow-based deploys).
