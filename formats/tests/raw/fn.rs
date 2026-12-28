use super::*;

#[test]
fn raw_decoder_rejects_malformed_input_without_panicking() {
    let result: Result<Vec<Rgba32FImage>, String> = Formats::decode(b"not a raw file", "dng");
    assert!(result.is_err());
}
