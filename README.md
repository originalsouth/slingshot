# Slingshot

A two-player gravity-shot duel: fire missiles, slingshot them around planets, hit the other ship.

This is a 2026 Rust + [macroquad](https://github.com/not-fl3/macroquad) rewrite of the original Python/pygame [Slingshot](https://github.com/ryanakca/slingshot) by Musther/Mak/Dreier/Kavanagh. Single binary on desktop, a single `.wasm` in the browser - same gameplay either way.

![Slingshot](assets/help.png)

## Run it - desktop

You need a Rust toolchain (install via [rustup](https://rustup.rs)). Then:

```sh
cargo run --release
```

That builds a native binary and opens an 800×600 game window. Works on Linux, macOS, and Windows (whatever macroquad supports - no extra system deps).

## Run it - browser

The repo is set up so the working tree itself is the static site. No `dist/`, no copy step.

```sh
rustup target add wasm32-unknown-unknown    # one-time
cargo wasm                                  # builds the wasm
darkhttpd .                                 # or any static server, e.g. python3 -m http.server
```

Then open `http://localhost:8080/` (darkhttpd's default) or whatever port your server picked.

`cargo wasm` is an alias defined in `.cargo/config.toml` for `cargo build --release --target wasm32-unknown-unknown`. The build artifact lands in `target/`; a committed symlink (`slingshot.wasm` → `target/wasm32-unknown-unknown/release/slingshot.wasm`) makes it visible at the repo root next to `index.html`.

After `cargo clean`, the symlink dangles until the next `cargo wasm` - that's expected.

### Hosting on a static site

Everything served lives at the repo root; nothing reaches across the network at runtime. To deploy, copy these to any static host:

```
index.html
mq_js_bundle.js     ← vendored macroquad/miniquad JS shim
slingshot.wasm      ← resolve the symlink before copying!
assets/
```

Hard-refresh your browser when you replace the wasm; service-worker caches will otherwise hand you the previous build.

## Controls

### Keyboard

| Key | Action |
|-----|--------|
| ← / → | Aim angle |
| ↑ / ↓ | Power |
| Space / Enter | Fire |
| Shift + arrow | Coarse adjustment (5°, 25 power) |
| Ctrl + arrow | Fine adjustment (0.25°, 1 power) |
| Alt + arrow | Super-fine adjustment (0.05°, 0.2 power) |
| Esc | Menu / back |

### Mouse / touch

| Action | Effect |
|--------|--------|
| Press + drag from your ship | Aims toward the cursor; power = drag distance (1:1 with pixels, capped at MAXPOWER) |
| Release | Fires |
| Tap menu item | Activates that item (single tap, no hover-then-click) |
| Tap −  / +  / OK on numeric menus | Decrement / increment / confirm |
| Tap anywhere on Welcome or Help | Advances |
| Tap ≡ (top-right) | Opens the menu - touch equivalent of Esc |

Mouse and keyboard work side-by-side - use whichever's handier. Two players share one device, alternating turns. Whoever's ship survives wins the round; first to the configured score wins the match.

## Project layout

```
src/
├── main.rs            Entry point + asset bootstrap
├── game.rs            Game state machine, scoring, render loop
├── settings.rs        Constants + mutable Config (serde-serializable)
├── assets.rs          Async texture/font loader (incl. colorkey conversion)
├── menu.rs            Welcome / Help / Standard / Numeric / Confirm menus
├── player.rs          Ship state, rotation, aim line
├── planet.rs          Planet + Blackhole, random placement w/ rejection
├── missile.rs         Gravity integration + collision detection (the core)
├── particle.rs        Explosion particle system
├── input.rs           Modifier-aware angle/power steps + key-repeat
└── persistence.rs     Settings persistence (no-op stub for now)

assets/                PNG sprites + FreeSansBold.ttf
index.html             Page template (loads mq_js_bundle.js + slingshot.wasm)
mq_js_bundle.js        Vendored macroquad/miniquad JS shim
slingshot.wasm         Symlink → target/wasm32-unknown-unknown/release/slingshot.wasm
.cargo/config.toml     Defines the `cargo wasm` alias
```

## Differences from the Python original

- **LAN multiplayer removed.** The browser sandbox blocks raw TCP sockets, and the desktop build follows suit for parity. Hot-seat play only.
- **Settings persistence is a no-op stub.** Planning to wire up `localStorage` via a `quad-storage`-aware JS bundle; for now, settings reset on refresh.
- **Sprite rotation is GPU-rotated** from a single frame, instead of blending between 8 pre-rendered frames.
- **Ship hit detection is bounding-box** instead of pygame's pixel-perfect `image.get_at` test. Slightly more forgiving - usually unnoticeable.

## Re-syncing the JS shim

`mq_js_bundle.js` is vendored from `https://not-fl3.github.io/miniquad-samples/mq_js_bundle.js` and pinned to the macroquad version listed in `Cargo.toml`. If you bump macroquad, re-download the shim and replace the file (preserving the header comment that records the source URL and pull date).

## License

GPL-2.0-or-later, matching the original Slingshot. See `LICENSE`.
