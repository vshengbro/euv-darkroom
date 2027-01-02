use super::*;

/// Decoded Lossless JPEG Huffman lookup table with fast 8-bit prefix acceleration.
#[derive(Clone)]
pub(crate) struct LjpegHuffTable {
    pub(crate) fast_sym: [u8; LJPEG_FAST_SIZE],
    pub(crate) fast_len: [u8; LJPEG_FAST_SIZE],
    pub(crate) max_code: [i32; 17],
    pub(crate) val_offset: [i32; 17],
    pub(crate) symbols: Vec<u8>,
}

/// MSB-first JPEG entropy bitstream reader handling `0xFF 0x00` byte stuffing.
pub(crate) struct LjpegBitReader<'a> {
    pub(crate) data: &'a [u8],
    pub(crate) pos: usize,
    pub(crate) bit_buf: u64,
    pub(crate) bit_cnt: u32,
}

/// Decoded Lossless JPEG SOF3 image payload and geometry.
pub(crate) struct LjpegFrame {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) components: usize,
    pub(crate) precision: u8,
    pub(crate) samples: Vec<u16>,
}
