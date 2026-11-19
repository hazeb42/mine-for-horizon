// Le serde_json de crates.io, que engine.rs lit par `crate::serde_json` (dans le mod, c'est celui du SDK).
use serde_json;

#[path = "../../mod/src/engine.rs"]
mod engine;
pub use engine::*;
