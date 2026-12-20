//! Encodes the reference values from `tests/cases/mod.rs` with the real
//! bincode 1.3.3 and stores the bytes in `tests/fixtures/`.
//!
//! Existing fixtures are never overwritten: a fixture whose bytes would change
//! is reported as an error and left untouched.
//!
//! `cargo run -- differential` instead decodes corrupted copies of every
//! fixture with both bincode 1.3.3 and `bincode1-compat` and reports every
//! input on which the two disagree.

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Serialize;
use serde::de::DeserializeOwned;

#[path = "../../../tests/cases/mod.rs"]
mod cases;

struct Generator {
    dir: PathBuf,
    seen: BTreeSet<&'static str>,
    created: Vec<&'static str>,
    unchanged: usize,
    errors: Vec<String>,
}

impl Generator {
    fn write(&mut self, name: &'static str, bytes: &[u8]) -> Result<(), String> {
        if !self.seen.insert(name) {
            return Err("duplicate case name".to_owned());
        }
        let path = self.dir.join(format!("{name}.bin"));
        match fs::read(&path) {
            Ok(existing) if existing == bytes => {
                self.unchanged += 1;
                Ok(())
            }
            Ok(_) => Err(
                "the committed fixture differs from what bincode 1.3.3 produces for the \
                 current case definition; fixtures are never overwritten"
                    .to_owned(),
            ),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                fs::write(&path, bytes).map_err(|err| format!("cannot write: {err}"))?;
                self.created.push(name);
                Ok(())
            }
            Err(err) => Err(format!("cannot read: {err}")),
        }
    }
}

impl cases::CaseVisitor for Generator {
    fn case<T>(&mut self, name: &'static str, value: &T)
    where
        T: Serialize + DeserializeOwned + PartialEq + Debug,
    {
        let result = bincode::serialize(value)
            .map_err(|err| format!("bincode failed to serialize: {err}"))
            .and_then(|bytes| {
                // The reference implementation must read back its own output.
                match bincode::deserialize::<T>(&bytes) {
                    Ok(decoded) if decoded == *value => Ok(bytes),
                    Ok(_) => Err("bincode round trip changed the value".to_owned()),
                    Err(err) => Err(format!("bincode failed to deserialize: {err}")),
                }
            })
            .and_then(|bytes| self.write(name, &bytes));
        if let Err(err) = result {
            self.errors.push(format!("{name}: {err}"));
        }
    }
}

/// Corrupted inputs tried per case in differential mode.
const DIFFERENTIAL_ROUNDS: u32 = 20_000;

/// Length prefixes worth planting into an input.
const GARBAGE_LENGTHS: [u64; 10] = [
    0,
    1,
    2,
    0xFF,
    0x0100_0000,
    0x0100_0001,
    0xFFFF_FFFF,
    0x0001_0000_0000,
    0x7FFF_FFFF_FFFF_FFFF,
    u64::MAX,
];

/// A small deterministic generator (xorshift64*): runs are reproducible.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound.max(1) as u64) as usize
    }
}

fn corrupt(original: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut bytes = original.to_vec();
    if bytes.is_empty() {
        return bytes;
    }
    for _ in 0..rng.below(4) {
        let index = rng.below(bytes.len());
        bytes[index] = rng.next() as u8;
    }
    if rng.below(3) == 0 {
        let length = GARBAGE_LENGTHS[rng.below(GARBAGE_LENGTHS.len())];
        let index = rng.below(bytes.len());
        for (slot, byte) in bytes[index..].iter_mut().zip(length.to_le_bytes()) {
            *slot = byte;
        }
    }
    if rng.below(4) == 0 {
        bytes.truncate(rng.below(bytes.len() + 1));
    }
    bytes
}

#[derive(Default)]
struct Differential {
    inputs: u64,
    both_ok: u64,
    both_err: u64,
    skipped_zero_sized: u64,
    mismatches: Vec<String>,
}

impl cases::CaseVisitor for Differential {
    fn case<T>(&mut self, name: &'static str, value: &T)
    where
        T: Serialize + DeserializeOwned + PartialEq + Debug,
    {
        let original = match bincode::serialize(value) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.mismatches
                    .push(format!("{name}: bincode failed to serialize: {err}"));
                return;
            }
        };
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ original.len() as u64);
        for _ in 0..DIFFERENTIAL_ROUNDS {
            let input = corrupt(&original, &mut rng);
            self.inputs += 1;
            let ours = bincode1_compat::deserialize::<T>(&input);
            if matches!(ours, Err(bincode1_compat::Error::ZeroSizedLimitExceeded)) {
                // The one documented divergence; bincode would loop here.
                self.skipped_zero_sized += 1;
                continue;
            }
            let reference = bincode::deserialize::<T>(&input);
            match (ours, reference) {
                (Err(_), Err(_)) => self.both_err += 1,
                (Ok(ours), Ok(reference)) => {
                    // Compare through the reference encoder as well, so that
                    // NaN payloads (never equal to themselves) do not count.
                    let same = ours == reference
                        || bincode::serialize(&ours).ok() == bincode::serialize(&reference).ok();
                    if same {
                        self.both_ok += 1;
                    } else {
                        self.mismatches.push(format!(
                            "{name}: values differ for {input:02x?}: ours {ours:?}, bincode {reference:?}"
                        ));
                    }
                }
                (ours, reference) => self.mismatches.push(format!(
                    "{name}: outcomes differ for {input:02x?}: ours {:?}, bincode {:?}",
                    ours.map(|_| "Ok"),
                    reference.map(|_| "Ok").map_err(|err| err.to_string()),
                )),
            }
        }
    }
}

fn differential() -> ExitCode {
    let mut run = Differential::default();
    cases::for_each_case(&mut run);
    println!(
        "{} inputs: {} accepted by both with equal values, {} rejected by both, \
         {} skipped (zero-sized limit), {} mismatches",
        run.inputs,
        run.both_ok,
        run.both_err,
        run.skipped_zero_sized,
        run.mismatches.len()
    );
    if run.mismatches.is_empty() {
        ExitCode::SUCCESS
    } else {
        for mismatch in run.mismatches.iter().take(50) {
            eprintln!("mismatch: {mismatch}");
        }
        ExitCode::FAILURE
    }
}

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        None => generate(),
        Some("differential") => differential(),
        Some(other) => {
            eprintln!("unknown mode `{other}`; run without arguments or with `differential`");
            ExitCode::FAILURE
        }
    }
}

fn generate() -> ExitCode {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    if let Err(err) = fs::create_dir_all(&dir) {
        eprintln!("cannot create {}: {err}", dir.display());
        return ExitCode::FAILURE;
    }
    let mut generator = Generator {
        dir,
        seen: BTreeSet::new(),
        created: Vec::new(),
        unchanged: 0,
        errors: Vec::new(),
    };
    cases::for_each_case(&mut generator);

    for name in &generator.created {
        println!("created   {name}.bin");
    }
    println!(
        "{} created, {} unchanged, {} failed",
        generator.created.len(),
        generator.unchanged,
        generator.errors.len()
    );
    if generator.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        for error in &generator.errors {
            eprintln!("error: {error}");
        }
        ExitCode::FAILURE
    }
}
