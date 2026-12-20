//! Byte-for-byte compatibility with bincode 1.3.3.
//!
//! Every file in `tests/fixtures/` was produced by the real bincode 1.3.3
//! (see `tools/fixture-gen`). For each of them this suite checks that
//! `serialize(value)` yields exactly those bytes and that
//! `deserialize(fixture)` yields exactly that value.

mod cases;

use std::collections::{BTreeSet, HashMap};
use std::error::Error;
use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};

use bincode1_compat::{deserialize, serialize};
use serde::Serialize;
use serde::de::DeserializeOwned;

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

fn read_fixture(name: &str) -> Result<Vec<u8>, String> {
    let path = fixture_dir().join(format!("{name}.bin"));
    fs::read(&path).map_err(|err| format!("cannot read {}: {err}", path.display()))
}

fn check<T>(name: &str, value: &T) -> Result<(), String>
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let fixture = read_fixture(name)?;

    let encoded = serialize(value).map_err(|err| format!("serialize failed: {err}"))?;
    if encoded != fixture {
        return Err(format!(
            "serialized bytes differ\n    ours:    {encoded:02x?}\n    bincode: {fixture:02x?}"
        ));
    }

    let decoded: T = deserialize(&fixture).map_err(|err| format!("deserialize failed: {err}"))?;
    if decoded != *value {
        return Err(format!(
            "deserialized value differs\n    ours:     {decoded:?}\n    expected: {value:?}"
        ));
    }
    Ok(())
}

#[derive(Default)]
struct Checker {
    names: BTreeSet<String>,
    failures: Vec<String>,
}

impl cases::CaseVisitor for Checker {
    fn case<T>(&mut self, name: &'static str, value: &T)
    where
        T: Serialize + DeserializeOwned + PartialEq + Debug,
    {
        if !self.names.insert(name.to_owned()) {
            self.failures.push(format!("{name}: duplicate case name"));
        }
        if let Err(message) = check(name, value) {
            self.failures.push(format!("{name}: {message}"));
        }
    }
}

#[test]
fn every_case_matches_its_bincode_fixture() {
    let mut checker = Checker::default();
    cases::for_each_case(&mut checker);
    assert!(
        checker.failures.is_empty(),
        "{} of {} cases failed:\n{}",
        checker.failures.len(),
        checker.names.len(),
        checker.failures.join("\n")
    );
}

#[test]
fn fixture_files_and_cases_are_the_same_set() -> Result<(), Box<dyn Error>> {
    let mut checker = Checker::default();
    cases::for_each_case(&mut checker);

    let mut files = BTreeSet::new();
    for entry in fs::read_dir(fixture_dir())? {
        let path = entry?.path();
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or("fixture file name is not UTF-8")?;
        assert_eq!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("bin"),
            "unexpected file in tests/fixtures: {}",
            path.display()
        );
        files.insert(stem.to_owned());
    }
    assert_eq!(files, checker.names);
    Ok(())
}

#[test]
fn hashmap_with_several_entries_reads_bincode_bytes() -> Result<(), Box<dyn Error>> {
    // The fixture was written from a `BTreeMap`; a map has one encoding
    // whatever the collection type, only the entry order is up to the writer.
    let fixture = read_fixture("btreemap_string_u32")?;
    let decoded: HashMap<String, u32> = deserialize(&fixture)?;
    let expected = HashMap::from([
        ("a".to_owned(), 1u32),
        ("b".to_owned(), 2),
        ("ключ".to_owned(), 3),
    ]);
    assert_eq!(decoded, expected);
    Ok(())
}

#[test]
fn borrowed_str_and_bytes_point_into_the_input() -> Result<(), Box<dyn Error>> {
    let fixture = read_fixture("string_non_ascii")?;
    let text: &str = deserialize(&fixture)?;
    assert_eq!(text, "Привет, мир! 你好 🌍");
    assert_eq!(serialize(text)?, fixture);
    let payload = fixture.get(8..).ok_or("fixture shorter than its prefix")?;
    assert!(std::ptr::eq(text.as_bytes(), payload));

    let fixture = read_fixture("bytes")?;
    let bytes: &[u8] = deserialize(&fixture)?;
    assert_eq!(bytes, [0u8, 1, 2, 0x7F, 0x80, 0xFF]);
    let payload = fixture.get(8..).ok_or("fixture shorter than its prefix")?;
    assert!(std::ptr::eq(bytes, payload));
    Ok(())
}

#[test]
fn trailing_bytes_are_ignored() -> Result<(), Box<dyn Error>> {
    let mut input = read_fixture("struct_nested")?;
    let expected: cases::Outer = deserialize(&input)?;
    input.extend_from_slice(&[0xFF; 16]);
    let decoded: cases::Outer = deserialize(&input)?;
    assert_eq!(decoded, expected);
    Ok(())
}
