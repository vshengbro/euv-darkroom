use super::*;

/// CPU raster surface driven by browser input and animation frames.
#[wasm_bindgen]
#[derive(Data)]
pub struct WebStudio {
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) studio: Studio,
}
