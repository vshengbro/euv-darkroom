pub(crate) const MAX_INPUT_BYTES: usize = 512 * 1024 * 1024;
pub(crate) const MAX_PIXELS: usize = 67_108_864;
pub(crate) const MAX_DECODED_BYTES: usize = if cfg!(all(
    target_pointer_width = "64",
    not(any(
        target_os = "android",
        target_os = "ios",
        target_env = "ohos"
    ))
)) {
    1024 * 1024 * 1024
} else {
    256 * 1024 * 1024
};
pub(crate) const MAX_FRAMES: usize = 4096;
pub(crate) const FORMAT_ERROR_DIMENSIONS: &str = "invalid or unsupported image dimensions";
pub(crate) const FORMAT_ERROR_MEMORY: &str = "image exceeds the decoded memory limit";
pub(crate) const FORMAT_ERROR_INPUT: &str = "input exceeds the byte limit";
pub(crate) const FORMAT_ERROR_FRAMES: &str = "invalid or excessive frame count";
pub(crate) const FORMAT_ERROR_EXTENSION: &str = "unsupported decode extension";
pub(crate) const FORMAT_ERROR_ENCODE: &str = "unsupported encode extension";
pub(crate) const FORMAT_ERROR_NONFINITE: &str = "image contains non-finite samples";
pub(crate) const FORMAT_ERROR_QUALITY: &str = "jpeg_quality must be in 1..=100";
pub(crate) const FORMAT_ERROR_WEBP_QUALITY: &str = "webp_quality must be in 1..=100";
pub(crate) const FORMAT_ERROR_ANIMATION: &str = "unsupported or invalid animation format";
pub(crate) const FORMAT_ERROR_PDF: &str = "PDF stream compression failed";
pub(crate) const FORMAT_ERROR_APNG: &str = "APNG stream encoding failed";
pub(crate) const JPEG_QUALITY: u8 = 95;
pub(crate) const WEBP_QUALITY_DEFAULT: u8 = 100;
pub(crate) const SRGB_LINEAR_THRESHOLD: f32 = 0.040_45;
pub(crate) const SRGB_KNEE: f32 = 0.003_130_8;
pub(crate) const SRGB_SHIFT: u32 = 14;
pub(crate) const SRGB_START: u32 = SRGB_KNEE.to_bits() >> SRGB_SHIFT;
pub(crate) const SRGB_END: u32 = 1.0_f32.to_bits() >> SRGB_SHIFT;
pub(crate) const SRGB_STEP: u32 = 1 << SRGB_SHIFT;
pub(crate) const EXT_PNG: &str = "png";
pub(crate) const EXT_APNG: &str = "apng";
pub(crate) const EXT_GIF: &str = "gif";
pub(crate) const EXT_TIF: &str = "tif";
pub(crate) const EXT_TIFF: &str = "tiff";
pub(crate) const EXT_JPG: &str = "jpg";
pub(crate) const EXT_JPEG: &str = "jpeg";
pub(crate) const EXT_WEBP: &str = "webp";
pub(crate) const EXT_EXR: &str = "exr";
pub(crate) const EXT_FITS: &str = "fits";
pub(crate) const EXT_FIT: &str = "fit";
pub(crate) const EXT_SER: &str = "ser";
pub(crate) const EXT_DNG: &str = "dng";
pub(crate) const EXT_PDF: &str = "pdf";
pub(crate) const EXT_SVG: &str = "svg";
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) const EXT_RAW: &str = "raw";
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) const EXT_CR2: &str = "cr2";
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) const EXT_CR3: &str = "cr3";
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) const EXT_NEF: &str = "nef";
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) const EXT_NRW: &str = "nrw";
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) const EXT_ARW: &str = "arw";
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) const EXT_ORF: &str = "orf";
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) const EXT_RAF: &str = "raf";
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) const EXT_RW2: &str = "rw2";
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) const EXT_PEF: &str = "pef";
pub(crate) const FITS_BLOCK_SIZE: usize = 2880;
pub(crate) const FITS_CARD_SIZE: usize = 80;
pub(crate) const SER_HEADER_SIZE: usize = 178;
pub(crate) const SER_MAGIC: &[u8; 14] = b"LUCAM-RECORDER";
pub(crate) const SER_TRAILER_SIZE: usize = 8;
pub(crate) const PNG_SIGNATURE: &[u8; 8] = &[137, 80, 78, 71, 13, 10, 26, 10];
pub(crate) const PNG_CHUNK_IHDR: &[u8; 4] = b"IHDR";
pub(crate) const PNG_CHUNK_ACTL: &[u8; 4] = b"acTL";
pub(crate) const PNG_CHUNK_FCTL: &[u8; 4] = b"fcTL";
pub(crate) const PNG_CHUNK_IDAT: &[u8; 4] = b"IDAT";
pub(crate) const PNG_CHUNK_FDAT: &[u8; 4] = b"fdAT";
pub(crate) const PNG_CHUNK_IEND: &[u8; 4] = b"IEND";
pub(crate) const PDF_HEADER: &[u8] = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n";
pub(crate) const PDF_OBJ_CATALOG: &str = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n";
pub(crate) const PDF_OBJ_PAGES: &str =
    "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n";
pub(crate) const PDF_STREAM_END: &[u8] = b"\nendstream\nendobj\n";
pub(crate) const PDF_XREF_ZERO: &str = "0000000000 65535 f \n";
pub(crate) const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
