//! Property tests: whatever is serialized reads back as the same value.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;

use bincode1_compat::{Error, deserialize, serialize};
use proptest::collection::{btree_map, hash_map, vec};
use proptest::option;
use proptest::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// A record mixing most of the serde data model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Record {
    id: u64,
    name: String,
    flag: bool,
    letter: char,
    signed: (i8, i16, i32, i64, i128),
    unsigned: (u8, u16, u32, u128),
    float_bits: (u32, u64),
    maybe: Option<Vec<Option<String>>>,
    blob: Vec<u8>,
    table: BTreeMap<String, Vec<u16>>,
    event: Event,
}

/// An enum with all four kinds of variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Event {
    Idle,
    Stopped,
    Code(u32),
    Moved(i16, i16),
    Named { label: String, weight: Option<u64> },
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        Just(Event::Idle),
        Just(Event::Stopped),
        any::<u32>().prop_map(Event::Code),
        any::<(i16, i16)>().prop_map(|(x, y)| Event::Moved(x, y)),
        (any::<String>(), any::<Option<u64>>())
            .prop_map(|(label, weight)| Event::Named { label, weight }),
    ]
}

fn record() -> impl Strategy<Value = Record> {
    (
        (any::<u64>(), any::<String>(), any::<bool>(), any::<char>()),
        any::<(i8, i16, i32, i64, i128)>(),
        any::<(u8, u16, u32, u128)>(),
        any::<(u32, u64)>(),
        option::of(vec(option::of(any::<String>()), 0..4)),
        vec(any::<u8>(), 0..64),
        btree_map(any::<String>(), vec(any::<u16>(), 0..4), 0..4),
        event(),
    )
        .prop_map(
            |(
                (id, name, flag, letter),
                signed,
                unsigned,
                float_bits,
                maybe,
                blob,
                table,
                event,
            )| {
                Record {
                    id,
                    name,
                    flag,
                    letter,
                    signed,
                    unsigned,
                    float_bits,
                    maybe,
                    blob,
                    table,
                    event,
                }
            },
        )
}

fn fail(error: Error) -> TestCaseError {
    TestCaseError::fail(error.to_string())
}

/// Serializes, deserializes and compares; also checks that trailing bytes are
/// ignored and that a truncated encoding is an unexpected EOF.
fn round_trip<T>(value: &T) -> Result<(), TestCaseError>
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let bytes = serialize(value).map_err(fail)?;
    let decoded: T = deserialize(&bytes).map_err(fail)?;
    prop_assert_eq!(&decoded, value);

    let mut padded = bytes.clone();
    padded.extend_from_slice(&[0xA5; 9]);
    let decoded: T = deserialize(&padded).map_err(fail)?;
    prop_assert_eq!(&decoded, value);

    if let Some((_, truncated)) = bytes.split_last() {
        prop_assert_eq!(
            deserialize::<T>(truncated).err(),
            Some(Error::UnexpectedEof)
        );
    }
    Ok(())
}

proptest! {
    #[test]
    fn integers(value in any::<(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128)>()) {
        round_trip(&value)?;
    }

    #[test]
    fn pointer_sized_integers(value in any::<(usize, isize)>()) {
        round_trip(&value)?;
    }

    #[test]
    fn bool_and_char(value in any::<(bool, char)>()) {
        round_trip(&value)?;
    }

    #[test]
    fn f32_keeps_every_bit(bits in any::<u32>()) {
        let bytes = serialize(&f32::from_bits(bits)).map_err(fail)?;
        let expected = bits.to_le_bytes().to_vec();
        prop_assert_eq!(&bytes, &expected);
        let decoded: f32 = deserialize(&bytes).map_err(fail)?;
        prop_assert_eq!(decoded.to_bits(), bits);
    }

    #[test]
    fn f64_keeps_every_bit(bits in any::<u64>()) {
        let bytes = serialize(&f64::from_bits(bits)).map_err(fail)?;
        let expected = bits.to_le_bytes().to_vec();
        prop_assert_eq!(&bytes, &expected);
        let decoded: f64 = deserialize(&bytes).map_err(fail)?;
        prop_assert_eq!(decoded.to_bits(), bits);
    }

    #[test]
    fn strings(value in any::<String>()) {
        round_trip(&value)?;
        let bytes = serialize(&value).map_err(fail)?;
        let borrowed: &str = deserialize(&bytes).map_err(fail)?;
        prop_assert_eq!(borrowed, value.as_str());
    }

    #[test]
    fn byte_vectors(value in vec(any::<u8>(), 0..512)) {
        round_trip(&value)?;
        // A `Vec<u8>` and a byte slice share one encoding.
        let bytes = serialize(&value).map_err(fail)?;
        let borrowed: &[u8] = deserialize(&bytes).map_err(fail)?;
        prop_assert_eq!(borrowed, value.as_slice());
    }

    #[test]
    fn nested_options_and_sequences(value in option::of(vec(option::of(vec(any::<i32>(), 0..8)), 0..8))) {
        round_trip(&value)?;
    }

    #[test]
    fn maps(
        ordered in btree_map(any::<u32>(), any::<String>(), 0..16),
        hashed in hash_map(any::<String>(), any::<(u8, Option<i64>)>(), 0..16),
    ) {
        round_trip(&ordered)?;
        round_trip(&hashed)?;
        // The collection type does not change how a map is read.
        let bytes = serialize(&ordered).map_err(fail)?;
        let as_hash_map: HashMap<u32, String> = deserialize(&bytes).map_err(fail)?;
        prop_assert_eq!(as_hash_map.len(), ordered.len());
        for (key, value) in &ordered {
            prop_assert_eq!(as_hash_map.get(key), Some(value));
        }
    }

    #[test]
    fn enums(value in event()) {
        round_trip(&value)?;
    }

    #[test]
    fn records(value in record()) {
        round_trip(&value)?;
    }

    #[test]
    fn sequences_of_records(value in vec(record(), 0..4)) {
        round_trip(&value)?;
    }
}
