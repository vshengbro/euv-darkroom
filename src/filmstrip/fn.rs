use super::*;

#[cfg(not(target_arch = "wasm32"))]
/// Export each visible layer as an independent frame, bottom first, over black.
///
/// # Arguments
///
/// - `&Document` - Immutable layer sequence with masks and curves.
/// - `u32` - Frame duration in milliseconds, exactly representable in GIF ticks.
///
/// # Returns
///
/// - `Result<Vec<u8>, String>` - Complete looping GIF or validation/encoder error.
pub(crate) fn encode(doc: &Document, delay: u32) -> Result<Vec<u8>, String> {
    let (w, h): (u32, u32) = doc.active_image().dimensions();
    let visible: Vec<&Layer> = visible_layers(doc);
    validate(w, h, visible.len(), delay)?;
    let mut bytes: Vec<u8> = Vec::new();
    let mut encoder: GifEncoder<&mut Vec<u8>> = start(&mut bytes)?;
    for layer in visible {
        append(&mut encoder, layer, delay)?;
    }
    drop(encoder);
    Ok(bytes)
}

/// Collect frame metadata in the same order as the visible image buffers.
///
/// # Arguments
///
/// - `&Document` - Committed snapshot.
///
/// # Returns
///
/// - `Vec<&Layer>` - Visible layers from bottom to top.
pub(crate) fn visible_layers(doc: &Document) -> Vec<&Layer> {
    doc.layers()
        .iter()
        .filter(|layer: &&Layer| layer.get_visible())
        .collect()
}

/// Reject invalid timings and oversized sequences before transferring pixels.
///
/// # Arguments
///
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `usize` - Visible layer count.
/// - `u32` - Frame duration in milliseconds.
///
/// # Returns
///
/// - `Result<(), String>` - Success or an actionable input error.
pub(crate) fn validate(w: u32, h: u32, count: usize, delay: u32) -> Result<(), String> {
    if !(20..=10_000).contains(&delay) || !delay.is_multiple_of(10) {
        return Err(DELAY_ERROR.into());
    }
    if count < 2 {
        return Err(NO_SEQUENCE.into());
    }
    let limit: u64 = if cfg!(target_pointer_width = "32") {
        16_000_000
    } else {
        64_000_000
    };
    if w.min(h) == 0
        || w.max(h) > u32::from(u16::MAX)
        || u64::from(w) * u64::from(h) * count as u64 > limit
    {
        return Err(TOO_LARGE.into());
    }
    Ok(())
}

/// Start an infinitely looping stream over caller-owned storage.
///
/// # Arguments
///
/// - `&mut Vec<u8>` - Encoded output storage.
///
/// # Returns
///
/// - `Result<GifEncoder<&mut Vec<u8>>, String>` - Live encoder or initialization error.
pub(crate) fn start(bytes: &mut Vec<u8>) -> Result<GifEncoder<&mut Vec<u8>>, String> {
    let mut encoder: GifEncoder<&mut Vec<u8>> = GifEncoder::new_with_speed(bytes, 10);
    encoder
        .set_repeat(Repeat::Infinite)
        .map_err(|e: ImageError| e.to_string())?;
    Ok(encoder)
}

/// Bake one layer over black and append it to a looping stream.
///
/// # Arguments
///
/// - `&mut GifEncoder<&mut Vec<u8>>` - Active GIF encoder.
/// - `&Layer` - Independent layer adjustments and pixels.
/// - `u32` - Frame duration in milliseconds.
///
/// # Returns
///
/// - `Result<(), String>` - Frame acceptance or encoder error.
pub(crate) fn append(
    encoder: &mut GifEncoder<&mut Vec<u8>>,
    layer: &Layer,
    delay: u32,
) -> Result<(), String> {
    let mut image: Rgba32FImage = layer.baked_image();
    for pixel in image.pixels_mut() {
        let alpha: f32 = pixel[3] * layer.get_opacity();
        for channel in &mut pixel.0[..3] {
            *channel *= alpha;
        }
        pixel[3] = 1.0;
    }
    let frame: Frame = Frame::from_parts(
        Formats::preview(&image, 0),
        0,
        0,
        Delay::from_numer_denom_ms(delay, 1),
    );
    encoder
        .encode_frame(frame)
        .map_err(|e: ImageError| e.to_string())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(module = "/web/gif.js")]
extern "C" {
    /// Run the module worker and release it on completion or error.
    ///
    /// # Arguments
    ///
    /// - `u32` - Canvas width.
    /// - `u32` - Canvas height.
    /// - `usize` - Visible frame count.
    /// - `u32` - Frame duration in milliseconds.
    /// - `&Function` - Callback copying one frame per request.
    ///
    /// # Returns
    ///
    /// - `Result<Uint8Array, JsValue>` - Transferred GIF or a rejected worker promise.
    #[wasm_bindgen(catch, js_name = encodeGif)]
    async fn encode_gif(
        w: u32,
        h: u32,
        count: usize,
        delay: u32,
        read: &Function,
    ) -> Result<Uint8Array, JsValue>;
}

#[cfg(target_arch = "wasm32")]
/// Lend an immutable snapshot to the browser until the worker returns.
///
/// # Arguments
///
/// - `&Document` - Committed snapshot.
/// - `u32` - Frame duration in milliseconds.
///
/// # Returns
///
/// - `Result<Uint8Array, String>` - Complete GIF or input and worker error.
pub(crate) async fn web_animation(doc: &Document, delay: u32) -> Result<Uint8Array, String> {
    let (w, h): (u32, u32) = doc.active_image().dimensions();
    let layers: Vec<&Layer> = visible_layers(doc);
    validate(w, h, layers.len(), delay)?;
    let images: Vec<&Rgba32FImage> = doc.images();
    let read: &dyn Fn(usize) -> Array = &|index: usize| {
        let Some(layer) = layers.get(index) else {
            return Array::new();
        };
        let mask: &[f32] = layer
            .mask()
            .filter(|_: &&[f32]| layer.get_mask_enabled())
            .unwrap_or_default();
        Array::of4(
            &Float32Array::from(images[index].as_raw().as_slice()),
            &Float32Array::from(mask),
            &Float32Array::from(layer.curves().as_flattened()),
            &JsValue::from(layer.get_opacity()),
        )
    };
    let source: ScopedClosure<'_, dyn Fn(usize) -> Array> = ScopedClosure::borrow(&read);
    encode_gif(w, h, layers.len(), delay, source.as_ref().unchecked_ref())
        .await
        .map_err(|error: JsValue| error.as_string().unwrap_or_else(|| WEB_ERROR.into()))
}

#[cfg(target_arch = "wasm32")]
/// Restore one frame from a worker transfer without rebuilding a whole project.
///
/// # Arguments
///
/// - `Array` - Linear pixels, enabled mask, curve knots and opacity.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
///
/// # Returns
///
/// - `Result<Layer, String>` - One validated image layer or a transfer error.
pub(crate) fn received_frame(data: Array, w: u32, h: u32) -> Result<Layer, String> {
    let samples: &dyn Fn(u32) -> Result<Float32Array, String> = &|index: u32| {
        data.get(index)
            .dyn_into()
            .map_err(|_: JsValue| WEB_ERROR.to_owned())
    };
    let pixels: Float32Array = samples(0)?;
    let mask: Float32Array = samples(1)?;
    let knots: Float32Array = samples(2)?;
    let size: u32 = w * h;
    if pixels.length() != size * 4
        || (mask.length() != 0 && mask.length() != size)
        || knots.length() != 20
    {
        return Err(WEB_ERROR.into());
    }
    let image: Rgba32FImage = Rgba32FImage::from_raw(w, h, pixels.to_vec()).ok_or(WEB_ERROR)?;
    let opacity: f32 = data.get(3).as_f64().ok_or(WEB_ERROR)? as f32;
    let mut layer: Layer = Layer::new(GIF.to_owned(), true, opacity, Blend::Normal, image)?;
    if mask.length() > 0 {
        layer = layer.with_mask(mask.to_vec(), true)?;
    }
    let mut curves: [[f32; 5]; 4] = [[0.0; 5]; 4];
    knots.copy_to(curves.as_flattened_mut());
    let mut frame: Document = Document::from_layers(vec![layer])?;
    frame.edit(Edit::Curves(curves))?;
    Ok(frame.layers()[0].clone())
}
