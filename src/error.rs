//! The error type shared by serialization and deserialization.

use std::fmt;
use std::str::Utf8Error;

/// Everything that can go wrong while encoding or decoding.
///
/// Decoding never panics: every malformed input is reported through one of
/// these variants.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The input ended before the value was complete.
    ///
    /// This is also returned when a string or byte-slice length prefix is
    /// larger than the number of bytes left, before any memory is allocated.
    UnexpectedEof,
    /// A `bool` was encoded as a byte other than `0` or `1`.
    InvalidBool(u8),
    /// A `char` was not encoded as a valid UTF-8 sequence.
    InvalidChar,
    /// A string was not valid UTF-8.
    InvalidUtf8(Utf8Error),
    /// An `Option` tag was a byte other than `0` or `1`.
    InvalidOptionTag(u8),
    /// A length prefix does not fit in `usize` on this platform.
    LengthOverflow(u64),
    /// The operation is not supported by the format.
    ///
    /// The format is not self-describing, so `deserialize_any`,
    /// `deserialize_ignored_any` and `deserialize_identifier` are rejected, as
    /// is serializing a sequence or map whose length is not known up front.
    Unsupported(&'static str),
    /// One `deserialize` call read more than 16 777 216 (2^24) sequence
    /// elements or map entries that occupy zero bytes.
    ///
    /// Such elements are not bounded by the input length, so a corrupted
    /// length prefix could otherwise keep the decoder busy for years.
    ZeroSizedLimitExceeded,
    /// An error reported by serde or by a `Serialize`/`Deserialize`
    /// implementation.
    Message(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof => f.write_str("unexpected end of input"),
            Self::InvalidBool(byte) => write!(f, "invalid bool encoding: {byte}"),
            Self::InvalidChar => f.write_str("invalid char encoding"),
            Self::InvalidUtf8(err) => write!(f, "invalid UTF-8 in string: {err}"),
            Self::InvalidOptionTag(byte) => write!(f, "invalid Option tag: {byte}"),
            Self::LengthOverflow(len) => write!(f, "length {len} does not fit in usize"),
            Self::Unsupported(what) => write!(f, "unsupported operation: {what}"),
            Self::ZeroSizedLimitExceeded => {
                f.write_str("too many zero-sized sequence elements or map entries")
            }
            Self::Message(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidUtf8(err) => Some(err),
            _ => None,
        }
    }
}

impl serde::ser::Error for Error {
    fn custom<T: fmt::Display>(msg: T) -> Self {
        Self::Message(msg.to_string())
    }
}

impl serde::de::Error for Error {
    fn custom<T: fmt::Display>(msg: T) -> Self {
        Self::Message(msg.to_string())
    }
}
