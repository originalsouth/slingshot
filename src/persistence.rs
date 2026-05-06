//! Settings persistence.
//!
//! For the WASM build we'd ideally use localStorage via `quad-storage`, but
//! that requires shipping a JS shim alongside the macroquad/miniquad
//! `mq_js_bundle.js`. For now this is a no-op stub: settings reset on
//! refresh. Wire up a real backend later by either including a
//! quad-storage-aware JS bundle or building a custom miniquad plugin.

use crate::settings::Config;

pub fn load() -> Config {
    Config::default()
}

pub fn save(_cfg: &Config) {
    // intentionally empty
}
