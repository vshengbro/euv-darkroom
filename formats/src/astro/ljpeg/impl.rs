use super::*;

/// Inherent implementation of [`LjpegHuffTable`].
impl LjpegHuffTable {
    /// Build a canonical JPEG Huffman decoding table from 16 bit-length counts and symbol list.
    ///
    /// # Arguments
    /// - `&[u8; 16]` - Number of codewords of bit lengths `1..=16`.
    /// - `&[u8]` - Huffman symbol values (categories `0..=16`).
    ///
    /// # Returns
    /// `Result<Self, String>` - Compiled lookup table or an error.
    pub(crate) fn build(counts: &[u8; 16], symbols: &[u8]) -> Result<Self, String> {
        let mut fast_sym: [u8; LJPEG_FAST_SIZE] = [0; LJPEG_FAST_SIZE];
        let mut fast_len: [u8; LJPEG_FAST_SIZE] = [0; LJPEG_FAST_SIZE];
        let mut max_code: [i32; 17] = [-1; 17];
        let mut val_offset: [i32; 17] = [0; 17];
        let mut code: i32 = 0;
        let mut sym_idx: usize = 0;
        for bits in 1..=16_usize {
            let count: usize = usize::from(counts[bits - 1]);
            if sym_idx + count > symbols.len() {
                return Err(LJPEG_ERROR_TABLE.to_string());
            }
            if count > 0 {
                val_offset[bits] = sym_idx as i32 - code;
                for _ in 0..count {
                    let sym: u8 = symbols[sym_idx];
                    if bits <= LJPEG_FAST_BITS as usize {
                        let shift: usize = LJPEG_FAST_BITS as usize - bits;
                        let start: usize = (code as usize) << shift;
                        let span: usize = 1 << shift;
                        for entry in start..(start + span).min(LJPEG_FAST_SIZE) {
                            fast_sym[entry] = sym;
                            fast_len[entry] = bits as u8;
                        }
                    }
                    code += 1;
                    sym_idx += 1;
                }
                max_code[bits] = code - 1;
            }
            code <<= 1;
        }
        Ok(Self {
            fast_sym,
            fast_len,
            max_code,
            val_offset,
            symbols: symbols.to_vec(),
        })
    }

    /// Decode one Huffman category symbol from the bitstream.
    ///
    /// # Arguments
    /// - `&mut LjpegBitReader<'_>` - Entropy bitstream reader.
    ///
    /// # Returns
    /// `Result<u8, String>` - Decoded category `0..=16` or an error.
    pub(crate) fn decode(&self, reader: &mut LjpegBitReader<'_>) -> Result<u8, String> {
        let Self {
            fast_sym,
            fast_len,
            max_code,
            val_offset,
            symbols,
        } = self;
        reader.refill();
        if reader.bit_cnt >= LJPEG_FAST_BITS {
            let peek: usize =
                ((reader.bit_buf >> (reader.bit_cnt - LJPEG_FAST_BITS)) & 0xFF) as usize;
            let len: u8 = fast_len[peek];
            if len != 0 {
                reader.bit_cnt -= u32::from(len);
                return Ok(fast_sym[peek]);
            }
        }
        let mut code: i32 = 0;
        for bits in 1..=16_usize {
            let bit: u32 = reader.read_bits(1)?;
            code = (code << 1) | bit as i32;
            if max_code[bits] >= 0 && code <= max_code[bits] {
                let idx: usize = (code + val_offset[bits]) as usize;
                return symbols
                    .get(idx)
                    .copied()
                    .ok_or_else(|| LJPEG_ERROR_DATA.to_string());
            }
        }
        Err(LJPEG_ERROR_DATA.to_string())
    }
}

/// Inherent implementation of [`LjpegBitReader`].
impl<'a> LjpegBitReader<'a> {
    /// Construct a bitstream reader positioned at the start of entropy-coded scan data.
    ///
    /// # Arguments
    /// - `&'a [u8]` - Remaining bytes after the SOS header.
    ///
    /// # Returns
    /// `Self` - Initialized bit reader.
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            bit_buf: 0,
            bit_cnt: 0,
        }
    }

    /// Refill the bit buffer to at least 32 bits when bytes remain.
    pub(crate) fn refill(&mut self) {
        let Self {
            data,
            pos,
            bit_buf,
            bit_cnt,
        } = self;
        while *bit_cnt <= 56 && *pos < data.len() {
            let b: u8 = data[*pos];
            if b == 0xFF {
                if *pos + 1 < data.len() && data[*pos + 1] == 0x00 {
                    *pos += 2;
                    *bit_buf = (*bit_buf << 8) | 0xFF;
                    *bit_cnt += 8;
                } else {
                    break;
                }
            } else {
                *pos += 1;
                *bit_buf = (*bit_buf << 8) | u64::from(b);
                *bit_cnt += 8;
            }
        }
    }

    /// Read `n` bits (`0..=16`) MSB-first from the stream.
    ///
    /// # Arguments
    /// - `u32` - Number of bits to read.
    ///
    /// # Returns
    /// `Result<u32, String>` - Unsigned bit value or a truncation error.
    pub(crate) fn read_bits(&mut self, n: u32) -> Result<u32, String> {
        if n == 0 {
            return Ok(0);
        }
        let need_refill: bool = {
            let Self { bit_cnt, .. } = self;
            *bit_cnt < n
        };
        if need_refill {
            self.refill();
        }
        let Self {
            bit_buf, bit_cnt, ..
        } = self;
        if *bit_cnt < n {
            return Err(LJPEG_ERROR_DATA.to_string());
        }
        *bit_cnt -= n;
        let mask: u64 = (1_u64 << n) - 1;
        Ok(((*bit_buf >> *bit_cnt) & mask) as u32)
    }

    /// Discard buffered bits and consume the next restart marker (`0xFFD0..=0xFFD7`) if present.
    pub(crate) fn consume_restart_marker(&mut self) {
        let Self {
            data,
            pos,
            bit_buf,
            bit_cnt,
        } = self;
        *bit_buf = 0;
        *bit_cnt = 0;
        while *pos + 1 < data.len() && data[*pos] == 0xFF {
            let next: u8 = data[*pos + 1];
            if next == 0xFF {
                *pos += 1;
                continue;
            }
            if (LJPEG_MARKER_RST0..=LJPEG_MARKER_RST7).contains(&next) {
                *pos += 2;
            }
            break;
        }
    }
}
