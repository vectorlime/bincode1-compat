//! Malformed input: every case must end in the right [`Error`] variant and
//! never in a panic.

mod cases;

use std::collections::{BTreeMap, HashMap};
use std::error::Error as StdError;
use std::fmt::Debug;
use std::fs;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::time::Duration;

use bincode1_compat::{Error, deserialize, serialize};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Serialize, Serializer};
use serde_bytes::ByteBuf;

type TestResult = Result<(), Box<dyn StdError>>;

/// A little-endian `u64` length prefix followed by `rest`.
fn with_len(len: u64, rest: &[u8]) -> Vec<u8> {
    let mut bytes = len.to_le_bytes().to_vec();
    bytes.extend_from_slice(rest);
    bytes
}

// ---------------------------------------------------------------------------
// Truncation: every strict prefix of every fixture is an unexpected EOF.
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Truncator {
    prefixes_checked: usize,
    failures: Vec<String>,
}

impl cases::CaseVisitor for Truncator {
    fn case<T>(&mut self, name: &'static str, _value: &T)
    where
        T: Serialize + DeserializeOwned + PartialEq + Debug,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(format!("{name}.bin"));
        let fixture = match fs::read(&path) {
            Ok(fixture) => fixture,
            Err(err) => {
                self.failures.push(format!("{name}: cannot read: {err}"));
                return;
            }
        };
        for cut in 0..fixture.len() {
            let Some(prefix) = fixture.get(..cut) else {
                continue;
            };
            self.prefixes_checked = self.prefixes_checked.saturating_add(1);
            match deserialize::<T>(prefix) {
                Err(Error::UnexpectedEof) => {}
                other => self.failures.push(format!(
                    "{name}: cut at {cut} of {}: expected UnexpectedEof, got {other:?}",
                    fixture.len()
                )),
            }
        }
    }
}

#[test]
fn every_truncated_fixture_is_an_unexpected_eof() {
    let mut truncator = Truncator::default();
    cases::for_each_case(&mut truncator);
    assert!(
        truncator.failures.is_empty(),
        "{}",
        truncator.failures.join("\n")
    );
    assert!(truncator.prefixes_checked > 1_000);
}

#[test]
fn empty_input() {
    assert_eq!(deserialize::<u8>(&[]), Err(Error::UnexpectedEof));
    assert_eq!(deserialize::<bool>(&[]), Err(Error::UnexpectedEof));
    assert_eq!(deserialize::<char>(&[]), Err(Error::UnexpectedEof));
    assert_eq!(deserialize::<String>(&[]), Err(Error::UnexpectedEof));
    assert_eq!(deserialize::<Option<u8>>(&[]), Err(Error::UnexpectedEof));
    assert_eq!(deserialize::<Vec<u8>>(&[]), Err(Error::UnexpectedEof));
    assert_eq!(deserialize::<cases::Shape>(&[]), Err(Error::UnexpectedEof));
    assert_eq!(deserialize::<()>(&[]), Ok(()));
}

// ---------------------------------------------------------------------------
// Invalid tags.
// ---------------------------------------------------------------------------

#[test]
fn invalid_bool() {
    for byte in 2..=u8::MAX {
        assert_eq!(deserialize::<bool>(&[byte]), Err(Error::InvalidBool(byte)));
    }
    assert_eq!(
        deserialize::<(bool, bool)>(&[1, 7]),
        Err(Error::InvalidBool(7))
    );
}

#[test]
fn invalid_option_tag() {
    for byte in 2..=u8::MAX {
        assert_eq!(
            deserialize::<Option<u8>>(&[byte, 0]),
            Err(Error::InvalidOptionTag(byte))
        );
    }
    assert_eq!(
        deserialize::<Option<Option<u8>>>(&[1, 2, 0]),
        Err(Error::InvalidOptionTag(2))
    );
}

#[test]
fn unknown_enum_variant_is_a_serde_message() {
    let result = deserialize::<cases::Shape>(&[5, 0, 0, 0]);
    assert!(matches!(result, Err(Error::Message(_))), "{result:?}");
    let result = deserialize::<cases::Shape>(&[0xFF; 4]);
    assert!(matches!(result, Err(Error::Message(_))), "{result:?}");
    let result = deserialize::<Result<u8, u8>>(&[2, 0, 0, 0, 0]);
    assert!(matches!(result, Err(Error::Message(_))), "{result:?}");
}

// ---------------------------------------------------------------------------
// Invalid UTF-8.
// ---------------------------------------------------------------------------

#[test]
fn invalid_char() {
    let invalid: [&[u8]; 12] = [
        &[0x80],                   // lone continuation byte
        &[0xBF],                   // lone continuation byte
        &[0xC0, 0x80],             // overlong 2-byte form
        &[0xC1, 0xBF],             // overlong 2-byte form
        &[0xC3, 0x28],             // bad continuation
        &[0xE0, 0x80, 0x80],       // overlong 3-byte form
        &[0xED, 0xA0, 0x80],       // UTF-16 surrogate
        &[0xE2, 0x82, 0x28],       // bad continuation
        &[0xF0, 0x80, 0x80, 0x80], // overlong 4-byte form
        &[0xF4, 0x90, 0x80, 0x80], // above U+10FFFF
        &[0xF5, 0x80, 0x80, 0x80], // invalid leading byte
        &[0xFF, 0xFF, 0xFF, 0xFF], // invalid leading byte
    ];
    for bytes in invalid {
        assert_eq!(
            deserialize::<char>(bytes),
            Err(Error::InvalidChar),
            "{bytes:02x?}"
        );
    }
}

#[test]
fn truncated_char_is_an_unexpected_eof() {
    assert_eq!(deserialize::<char>(&[0xC3]), Err(Error::UnexpectedEof));
    assert_eq!(
        deserialize::<char>(&[0xE2, 0x82]),
        Err(Error::UnexpectedEof)
    );
    assert_eq!(
        deserialize::<char>(&[0xF0, 0x9F, 0x98]),
        Err(Error::UnexpectedEof)
    );
}

#[test]
fn invalid_utf8_in_strings() {
    let invalid: [&[u8]; 4] = [
        &[0xFF, 0xFE],
        &[b'a', 0x80],
        &[0xED, 0xA0, 0x80],
        &[0xE2, 0x82],
    ];
    for payload in invalid {
        let len = u64::try_from(payload.len()).unwrap_or(u64::MAX);
        let input = with_len(len, payload);
        let owned = deserialize::<String>(&input);
        assert!(matches!(owned, Err(Error::InvalidUtf8(_))), "{owned:?}");
        let borrowed = deserialize::<&str>(&input);
        assert!(
            matches!(borrowed, Err(Error::InvalidUtf8(_))),
            "{borrowed:?}"
        );
        let path = deserialize::<PathBuf>(&input);
        assert!(matches!(path, Err(Error::InvalidUtf8(_))), "{path:?}");
        // The same bytes are fine as raw bytes.
        assert_eq!(deserialize::<&[u8]>(&input), Ok(payload));
    }
}

// ---------------------------------------------------------------------------
// Garbage lengths.
// ---------------------------------------------------------------------------

/// Lengths that are far larger than any input used here but still fit in
/// `usize` on a 32-bit target.
const HUGE_LENGTHS: [u64; 3] = [6, 0x0100_0000, 0xFFFF_FFFF];

#[test]
fn length_larger_than_the_remaining_input() {
    for len in HUGE_LENGTHS {
        let input = with_len(len, b"abcde");
        assert_eq!(deserialize::<String>(&input), Err(Error::UnexpectedEof));
        assert_eq!(deserialize::<&str>(&input), Err(Error::UnexpectedEof));
        assert_eq!(deserialize::<&[u8]>(&input), Err(Error::UnexpectedEof));
        assert_eq!(deserialize::<ByteBuf>(&input), Err(Error::UnexpectedEof));
        assert_eq!(deserialize::<PathBuf>(&input), Err(Error::UnexpectedEof));
        assert_eq!(deserialize::<Vec<u8>>(&input), Err(Error::UnexpectedEof));
        assert_eq!(deserialize::<Vec<u32>>(&input), Err(Error::UnexpectedEof));
        assert_eq!(
            deserialize::<Vec<(u64, cases::Marker)>>(&input),
            Err(Error::UnexpectedEof)
        );
        assert_eq!(
            deserialize::<HashMap<u8, u8>>(&input),
            Err(Error::UnexpectedEof)
        );
        assert_eq!(
            deserialize::<BTreeMap<u16, Vec<u8>>>(&input),
            Err(Error::UnexpectedEof)
        );
        let mut tagged = vec![1u8];
        tagged.extend_from_slice(&input);
        assert_eq!(
            deserialize::<Option<Vec<String>>>(&tagged),
            Err(Error::UnexpectedEof)
        );
    }
}

#[cfg(target_pointer_width = "64")]
#[test]
fn length_near_u64_max() {
    for len in [u64::MAX, u64::MAX.wrapping_sub(1), 0x8000_0000_0000_0000] {
        let input = with_len(len, b"abcde");
        assert_eq!(deserialize::<String>(&input), Err(Error::UnexpectedEof));
        assert_eq!(deserialize::<&[u8]>(&input), Err(Error::UnexpectedEof));
        assert_eq!(deserialize::<Vec<u64>>(&input), Err(Error::UnexpectedEof));
        assert_eq!(
            deserialize::<HashMap<String, String>>(&input),
            Err(Error::UnexpectedEof)
        );
    }
}

#[cfg(target_pointer_width = "32")]
#[test]
fn length_that_does_not_fit_in_usize() {
    let len = 0x1_0000_0000;
    let input = with_len(len, b"abcde");
    assert_eq!(
        deserialize::<String>(&input),
        Err(Error::LengthOverflow(len))
    );
    assert_eq!(
        deserialize::<Vec<u8>>(&input),
        Err(Error::LengthOverflow(len))
    );
    assert_eq!(
        deserialize::<HashMap<u8, u8>>(&input),
        Err(Error::LengthOverflow(len))
    );
}

// ---------------------------------------------------------------------------
// Zero-sized elements.
// ---------------------------------------------------------------------------

/// The documented limit: 2^24 zero-sized elements per call.
const ZERO_SIZED_LIMIT: u64 = 16_777_216;

#[test]
fn zero_sized_elements_up_to_the_limit_are_read() -> TestResult {
    let small: Vec<()> = deserialize(&with_len(1_000, &[]))?;
    assert_eq!(small.len(), 1_000);

    let at_limit: Vec<()> = deserialize(&with_len(ZERO_SIZED_LIMIT, &[]))?;
    assert_eq!(u64::try_from(at_limit.len())?, ZERO_SIZED_LIMIT);
    Ok(())
}

#[test]
fn zero_sized_elements_beyond_the_limit_are_rejected() {
    let input = with_len(ZERO_SIZED_LIMIT.saturating_add(1), &[]);
    assert_eq!(
        deserialize::<Vec<()>>(&input),
        Err(Error::ZeroSizedLimitExceeded)
    );
    assert_eq!(
        deserialize::<Vec<cases::Marker>>(&input),
        Err(Error::ZeroSizedLimitExceeded)
    );
    assert_eq!(
        deserialize::<Vec<[u8; 0]>>(&input),
        Err(Error::ZeroSizedLimitExceeded)
    );
    assert_eq!(
        deserialize::<Vec<((), cases::Marker)>>(&input),
        Err(Error::ZeroSizedLimitExceeded)
    );
    assert_eq!(
        deserialize::<HashMap<(), ()>>(&input),
        Err(Error::ZeroSizedLimitExceeded)
    );
    assert_eq!(
        deserialize::<BTreeMap<(), cases::Marker>>(&input),
        Err(Error::ZeroSizedLimitExceeded)
    );

    // Still a valid `usize` on a 32-bit target.
    let input = with_len(0xFFFF_FFFF, &[]);
    assert_eq!(
        deserialize::<Vec<()>>(&input),
        Err(Error::ZeroSizedLimitExceeded)
    );
}

#[cfg(target_pointer_width = "64")]
#[test]
fn zero_sized_elements_with_a_garbage_length_are_rejected() {
    for len in [1u64 << 60, u64::MAX] {
        let input = with_len(len, &[]);
        assert_eq!(
            deserialize::<Vec<()>>(&input),
            Err(Error::ZeroSizedLimitExceeded)
        );
        assert_eq!(
            deserialize::<HashMap<(), ()>>(&input),
            Err(Error::ZeroSizedLimitExceeded)
        );
    }
}

#[test]
fn zero_sized_budget_is_shared_by_nested_sequences() {
    // Three inner sequences of 2^23 elements each: every one is under the
    // limit on its own, together they are over it.
    let inner = with_len(8_388_608, &[]);
    let mut input = with_len(3, &[]);
    for _ in 0..3 {
        input.extend_from_slice(&inner);
    }
    assert_eq!(
        deserialize::<Vec<Vec<()>>>(&input),
        Err(Error::ZeroSizedLimitExceeded)
    );
}

// ---------------------------------------------------------------------------
// Values rejected by serde's own `Deserialize` implementations.
// ---------------------------------------------------------------------------

#[test]
fn values_rejected_by_serde_are_messages() {
    let zero = deserialize::<NonZeroU32>(&[0, 0, 0, 0]);
    assert!(matches!(zero, Err(Error::Message(_))), "{zero:?}");

    // u64::MAX seconds plus two extra seconds worth of nanoseconds overflows.
    let mut input = u64::MAX.to_le_bytes().to_vec();
    input.extend_from_slice(&2_000_000_000u32.to_le_bytes());
    let overflow = deserialize::<Duration>(&input);
    assert!(matches!(overflow, Err(Error::Message(_))), "{overflow:?}");
}

// ---------------------------------------------------------------------------
// Operations the format does not support.
// ---------------------------------------------------------------------------

/// Needs a self-describing format: asks the deserializer what comes next.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Untagged {
    Number(u32),
    Text(String),
}

/// Needs field identifiers in the input.
#[derive(Debug, Deserialize)]
struct Flattened {
    #[serde(flatten)]
    rest: BTreeMap<String, u32>,
}

#[test]
fn self_describing_operations_are_unsupported() {
    let input = [1u8; 32];

    let any = deserialize::<IgnoredAny>(&input);
    assert!(matches!(any, Err(Error::Unsupported(_))), "{any:?}");

    let untagged = deserialize::<Untagged>(&input)
        .map(|value| match value {
            Untagged::Number(number) => number.to_string(),
            Untagged::Text(text) => text,
        })
        .err();
    assert!(
        matches!(untagged, Some(Error::Unsupported(_))),
        "{untagged:?}"
    );

    let flattened = deserialize::<Flattened>(&input)
        .map(|value| value.rest)
        .err();
    assert!(
        matches!(flattened, Some(Error::Unsupported(_))),
        "{flattened:?}"
    );
}

/// Serializes as a sequence whose length is not known up front.
struct UnsizedSeq;

impl Serialize for UnsizedSeq {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(None)?;
        seq.serialize_element(&1u8)?;
        seq.end()
    }
}

/// Serializes as a map whose length is not known up front.
struct UnsizedMap;

impl Serialize for UnsizedMap {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry(&1u8, &2u8)?;
        map.end()
    }
}

/// Serializes an iterator that cannot report its exact length.
struct Filtered(Vec<u8>);

impl Serialize for Filtered {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter().filter(|byte| **byte > 1))
    }
}

#[test]
fn sequences_and_maps_without_a_length_are_unsupported() {
    let seq = serialize(&UnsizedSeq);
    assert!(matches!(seq, Err(Error::Unsupported(_))), "{seq:?}");
    let map = serialize(&UnsizedMap);
    assert!(matches!(map, Err(Error::Unsupported(_))), "{map:?}");
    let filtered = serialize(&Filtered(vec![1, 2, 3]));
    assert!(
        matches!(filtered, Err(Error::Unsupported(_))),
        "{filtered:?}"
    );
}

// ---------------------------------------------------------------------------
// The error type itself.
// ---------------------------------------------------------------------------

#[test]
fn error_implements_the_expected_traits() {
    let from_ser = <Error as serde::ser::Error>::custom("ser failed");
    assert_eq!(from_ser, Error::Message("ser failed".to_owned()));
    let from_de = <Error as serde::de::Error>::custom("de failed");
    assert_eq!(from_de, Error::Message("de failed".to_owned()));
    assert_eq!(from_de.to_string(), "de failed");

    let invalid = deserialize::<String>(&with_len(1, &[0xFF])).err();
    assert!(
        matches!(invalid, Some(Error::InvalidUtf8(_))),
        "{invalid:?}"
    );
    assert!(invalid.as_ref().and_then(|error| error.source()).is_some());
    assert!(invalid.is_some_and(|error| !error.to_string().is_empty()));

    let all = [
        Error::UnexpectedEof,
        Error::InvalidBool(2),
        Error::InvalidChar,
        Error::InvalidOptionTag(2),
        Error::LengthOverflow(u64::MAX),
        Error::Unsupported("x"),
        Error::ZeroSizedLimitExceeded,
        Error::Message("m".to_owned()),
    ];
    for error in all {
        assert!(!error.to_string().is_empty());
        assert!(error.source().is_none());
    }
}
