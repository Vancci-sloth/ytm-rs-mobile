//! What the build packs into the binary (`pack` in build/generated.rs): the languages, the
//! player-script solver and, on the phone, the fonts.

/// `packed`, as it was written. Not kept: who reads it more than once keeps it.
pub fn bytes(packed: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut out = Vec::with_capacity(packed.len() * 4);
    // Packed by this build, so it can only fail in a damaged binary.
    flate2::read::DeflateDecoder::new(packed).read_to_end(&mut out).expect("what the build packed");
    out.shrink_to_fit();
    out
}

/// `bytes`, of a text.
pub fn text(packed: &[u8]) -> String {
    String::from_utf8(bytes(packed)).expect("packed from UTF-8 files")
}
