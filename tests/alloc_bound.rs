//! Memory bound: decoding corrupted input must not allocate by garbage
//! lengths.
//!
//! A counting allocator tracks the peak heap usage of the whole test binary,
//! so this file holds exactly one test. The inputs are at most a few hundred
//! bytes long; honest decoding of them needs kilobytes, while a single
//! allocation sized by a corrupted length prefix would need gigabytes.

mod cases;
mod mutate;

use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::fs;
use std::marker::PhantomData;
use std::path::Path;

use bincode1_compat::deserialize;
use proptest::prelude::*;
use proptest::test_runner::{Config, TestRunner};
use serde::de::{DeserializeOwned, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

/// Peak heap usage allowed for the whole test, in bytes.
const PEAK_LIMIT: usize = 8 * 1024 * 1024;

/// Corrupted inputs tried per type.
const CASES_PER_TYPE: u32 = 128;

/// A sequence whose visitor trusts `size_hint` blindly, unlike the standard
/// library collections, which serde caps on its own.
#[derive(Debug, PartialEq, Serialize)]
struct EagerSeq(Vec<u64>);

impl<'de> Deserialize<'de> for EagerSeq {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EagerVisitor;

        impl<'de> Visitor<'de> for EagerVisitor {
            type Value = EagerSeq;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a sequence of u64")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<EagerSeq, A::Error> {
                let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                Ok(EagerSeq(items))
            }
        }

        deserializer.deserialize_seq(EagerVisitor)
    }
}

/// A map whose visitor trusts `size_hint` blindly.
#[derive(Debug, PartialEq, Serialize)]
struct EagerMap(HashMap<u32, [u64; 4]>);

impl<'de> Deserialize<'de> for EagerMap {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EagerVisitor;

        impl<'de> Visitor<'de> for EagerVisitor {
            type Value = EagerMap;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map from u32 to four u64")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<EagerMap, A::Error> {
                let mut entries = HashMap::with_capacity(map.size_hint().unwrap_or(0));
                while let Some((key, value)) = map.next_entry()? {
                    entries.insert(key, value);
                }
                Ok(EagerMap(entries))
            }
        }

        deserializer.deserialize_map(EagerVisitor)
    }
}

/// Decodes many inputs as `T`, discarding values and errors alike: only the
/// allocator's bookkeeping matters here.
struct Decode<T>(PhantomData<T>);

impl<T: DeserializeOwned> Decode<T> {
    fn run(strategy: &impl Strategy<Value = Vec<u8>>) -> Result<(), String> {
        let mut runner = TestRunner::new(Config::with_cases(CASES_PER_TYPE));
        runner
            .run(strategy, |input| {
                drop(deserialize::<T>(&input));
                Ok(())
            })
            .map_err(|err| err.to_string())
    }
}

#[derive(Default)]
struct Corruptor {
    failures: Vec<String>,
}

impl cases::CaseVisitor for Corruptor {
    fn case<T>(&mut self, name: &'static str, _value: &T)
    where
        T: Serialize + DeserializeOwned + PartialEq + Debug,
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(format!("{name}.bin"));
        let result = fs::read(&path)
            .map_err(|err| format!("cannot read: {err}"))
            .and_then(|fixture| Decode::<T>::run(&mutate::corrupted(fixture)));
        if let Err(err) = result {
            self.failures.push(format!("{name}: {err}"));
        }
    }
}

#[test]
fn peak_heap_usage_stays_bounded() {
    let profiler = dhat::Profiler::builder().testing().build();

    let mut corruptor = Corruptor::default();
    cases::for_each_case(&mut corruptor);
    let noise = mutate::length_then_noise();
    for result in [
        Decode::<EagerSeq>::run(&noise),
        Decode::<EagerMap>::run(&noise),
        Decode::<Vec<EagerSeq>>::run(&noise),
        Decode::<String>::run(&noise),
        Decode::<Vec<u8>>::run(&noise),
        Decode::<Vec<[u64; 32]>>::run(&noise),
        Decode::<Vec<()>>::run(&noise),
        Decode::<HashMap<String, Vec<String>>>::run(&noise),
        Decode::<cases::KitchenSink>::run(&noise),
    ] {
        if let Err(err) = result {
            corruptor.failures.push(err);
        }
    }

    let peak = dhat::HeapStats::get().max_bytes;
    drop(profiler);

    assert!(
        corruptor.failures.is_empty(),
        "{}",
        corruptor.failures.join("\n")
    );
    assert!(
        peak <= PEAK_LIMIT,
        "peak heap usage was {peak} bytes, the limit is {PEAK_LIMIT}"
    );
}
