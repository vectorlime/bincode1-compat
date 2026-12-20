//! Randomized robustness tests: `deserialize` must survive any input.
//!
//! This is the stable-toolchain stand-in for a coverage-guided fuzzer. The
//! inputs are arbitrary bytes, garbage length prefixes and corrupted copies of
//! the bincode fixtures (which start on every branch of the format).
//!
//! Run a longer session with, for example,
//! `PROPTEST_CASES=20000 cargo test --release --test robustness`.

mod cases;
mod mutate;

use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use bincode1_compat::{deserialize, serialize};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::test_runner::{Config, TestRunner};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_bytes::ByteBuf;
use uuid::Uuid;

/// Decodes `input` as `T`. Any outcome but a panic is acceptable; a value
/// that does decode must also survive a round trip through `serialize`.
fn survives<T: Serialize + DeserializeOwned>(input: &[u8]) -> Result<(), TestCaseError> {
    if let Ok(value) = deserialize::<T>(input) {
        let bytes = serialize(&value).map_err(|err| TestCaseError::fail(err.to_string()))?;
        prop_assert!(deserialize::<T>(&bytes).is_ok());
    }
    Ok(())
}

/// Decodes `input` as every type of interest.
fn survives_as_any_type(input: &[u8]) -> Result<(), TestCaseError> {
    survives::<bool>(input)?;
    survives::<char>(input)?;
    survives::<(u128, i128, f32, f64)>(input)?;
    survives::<String>(input)?;
    survives::<PathBuf>(input)?;
    survives::<ByteBuf>(input)?;
    survives::<Vec<u8>>(input)?;
    survives::<Vec<u64>>(input)?;
    survives::<Vec<String>>(input)?;
    survives::<Vec<Vec<u16>>>(input)?;
    survives::<Option<Vec<Option<String>>>>(input)?;
    survives::<HashMap<String, u32>>(input)?;
    survives::<BTreeMap<u8, Vec<String>>>(input)?;
    survives::<Uuid>(input)?;
    survives::<IpAddr>(input)?;
    survives::<Duration>(input)?;
    survives::<cases::Shape>(input)?;
    survives::<Vec<cases::Shape>>(input)?;
    survives::<cases::Outer>(input)?;
    survives::<cases::KitchenSink>(input)?;
    Ok(())
}

proptest! {
    #[test]
    fn arbitrary_bytes(input in vec(any::<u8>(), 0..512)) {
        survives_as_any_type(&input)?;
    }

    #[test]
    fn garbage_length_then_arbitrary_bytes(input in mutate::length_then_noise()) {
        survives_as_any_type(&input)?;
    }
}

/// Corrupts every fixture and decodes it as the type it was written from.
#[derive(Default)]
struct Corruptor {
    cases: usize,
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
        let fixture = match fs::read(&path) {
            Ok(fixture) => fixture,
            Err(err) => {
                self.failures.push(format!("{name}: cannot read: {err}"));
                return;
            }
        };
        self.cases = self.cases.saturating_add(1);
        let mut runner = TestRunner::new(Config::default());
        if let Err(err) = runner.run(&mutate::corrupted(fixture), |input| survives::<T>(&input)) {
            self.failures.push(format!("{name}: {err}"));
        }
    }
}

#[test]
fn corrupted_fixtures() {
    let mut corruptor = Corruptor::default();
    cases::for_each_case(&mut corruptor);
    assert!(
        corruptor.failures.is_empty(),
        "{}",
        corruptor.failures.join("\n")
    );
    assert!(corruptor.cases > 0);
}
