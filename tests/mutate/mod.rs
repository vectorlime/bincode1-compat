//! Input corruption shared by the robustness and allocation tests.

use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;

/// Length prefixes worth planting into an input: small, around the
/// zero-sized-element limit, around the 32-bit boundary, and enormous.
pub fn garbage_length() -> impl Strategy<Value = u64> {
    prop_oneof![
        0u64..=64,
        Just(0xFF),
        Just(0xFFFF),
        Just(0x0100_0000),
        Just(0x0100_0001),
        Just(0x7FFF_FFFF),
        Just(0xFFFF_FFFF),
        Just(0x0001_0000_0000),
        Just(0x1000_0000_0000_0000),
        Just(0x7FFF_FFFF_FFFF_FFFF),
        Just(u64::MAX),
        any::<u64>(),
    ]
}

/// Corrupted variants of `original`: a few overwritten bytes, an optional
/// little-endian `u64` planted at an arbitrary offset (to hit length
/// prefixes), an optional truncation and a few trailing bytes.
pub fn corrupted(original: Vec<u8>) -> impl Strategy<Value = Vec<u8>> {
    let len = original.len();
    let offset = 0..len.max(1);
    (
        vec((offset.clone(), any::<u8>()), 0..4),
        option::of((offset, garbage_length())),
        option::of(0..=len),
        vec(any::<u8>(), 0..9),
    )
        .prop_map(move |(edits, planted, cut, tail)| {
            let mut bytes = original.clone();
            for (index, byte) in edits {
                if let Some(slot) = bytes.get_mut(index) {
                    *slot = byte;
                }
            }
            if let Some((index, length)) = planted {
                for (slot, byte) in bytes.iter_mut().skip(index).zip(length.to_le_bytes()) {
                    *slot = byte;
                }
            }
            if let Some(cut) = cut {
                bytes.truncate(cut);
            }
            bytes.extend_from_slice(&tail);
            bytes
        })
}

/// A garbage length prefix followed by arbitrary bytes.
pub fn length_then_noise() -> impl Strategy<Value = Vec<u8>> {
    (garbage_length(), vec(any::<u8>(), 0..256)).prop_map(|(length, noise)| {
        let mut bytes = length.to_le_bytes().to_vec();
        bytes.extend_from_slice(&noise);
        bytes
    })
}
