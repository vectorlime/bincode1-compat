//! A standalone implementation of the bincode 1.x wire format on top of
//! [`serde`].
//!
//! The crate reads and writes exactly the bytes produced by
//! `bincode::serialize` and accepted by `bincode::deserialize` in bincode
//! 1.3.3 with its default settings: fixed-width little-endian integers, no
//! size limit, trailing bytes allowed when reading.
//!
//! ```
//! # fn main() -> Result<(), bincode1_compat::Error> {
//! let bytes = bincode1_compat::serialize(&(7u16, "hi"))?;
//! assert_eq!(bytes, [7, 0, 2, 0, 0, 0, 0, 0, 0, 0, b'h', b'i']);
//!
//! let (number, text): (u16, &str) = bincode1_compat::deserialize(&bytes)?;
//! assert_eq!((number, text), (7, "hi"));
//! # Ok(())
//! # }
//! ```
//!
//! Decoding is hardened against corrupted input: it never panics, never
//! allocates based on an unchecked length prefix, and bounds the work spent on
//! zero-sized sequence elements (see [`Error::ZeroSizedLimitExceeded`]).

mod de;
mod error;
mod ser;

pub use error::Error;

use serde::{Deserialize, Serialize};

/// Serializes `value` into a new byte vector.
///
/// # Errors
///
/// Returns [`Error::Unsupported`] when the value contains a sequence or map
/// whose length is not known up front, and [`Error::Message`] when a
/// `Serialize` implementation reports an error.
pub fn serialize<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, Error> {
    let mut serializer = ser::Serializer::new();
    value.serialize(&mut serializer)?;
    Ok(serializer.into_bytes())
}

/// Deserializes a value from the start of `bytes`.
///
/// Bytes left after the value are ignored. Strings and byte slices may borrow
/// from `bytes`.
///
/// # Errors
///
/// Returns an [`Error`] describing the first problem found in the input; this
/// function never panics on malformed data.
pub fn deserialize<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, Error> {
    let mut deserializer = de::Deserializer::new(bytes);
    T::deserialize(&mut deserializer)
}
