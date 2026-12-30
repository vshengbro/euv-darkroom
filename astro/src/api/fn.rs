/// Computes a deterministic 64-bit mixer for sample jitter.
///
/// # Arguments
///
/// - `u64` - Input ordinal.
///
/// # Returns
///
/// - `u64` - Mixed ordinal.
pub(crate) fn mix64(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}
