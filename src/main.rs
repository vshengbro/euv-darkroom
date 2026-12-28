#[cfg(not(target_arch = "wasm32"))]
use {euv_darkroom::Darkroom, std::env::args};

#[cfg(not(target_arch = "wasm32"))]
/// Dispatch native launch arguments or leave startup to the WebAssembly host.
///
/// # Returns
///
/// - `Result<(), String>`: Completion status or launch error.
fn main() -> Result<(), String> {
    Darkroom::launch(args().skip(1).collect())
}

#[cfg(target_arch = "wasm32")]
/// Dispatch native launch arguments or leave startup to the WebAssembly host.
fn main() {}
