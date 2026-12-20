//! Deserializer reading the bincode 1.x default encoding from a byte slice.

use serde::de::value::U32Deserializer;
use serde::de::{self, DeserializeSeed, Visitor};

use crate::Error;

/// How many zero-sized sequence elements and map entries one `deserialize`
/// call may read.
///
/// An element that occupies at least one byte is bounded by the input length;
/// an element that occupies none is not, so a corrupted length prefix in front
/// of, say, a `Vec<()>` could otherwise ask for 2^64 iterations.
const ZERO_SIZED_LIMIT: u32 = 16_777_216;

/// Reads values from a borrowed byte slice.
pub(crate) struct Deserializer<'de> {
    /// The bytes that have not been consumed yet.
    input: &'de [u8],
    /// What is left of [`ZERO_SIZED_LIMIT`] for this call.
    zero_sized_left: u32,
}

impl<'de> Deserializer<'de> {
    pub(crate) fn new(input: &'de [u8]) -> Self {
        Self {
            input,
            zero_sized_left: ZERO_SIZED_LIMIT,
        }
    }

    /// Consumes exactly `len` bytes.
    fn take(&mut self, len: usize) -> Result<&'de [u8], Error> {
        let (head, tail) = self
            .input
            .split_at_checked(len)
            .ok_or(Error::UnexpectedEof)?;
        self.input = tail;
        Ok(head)
    }

    /// Consumes exactly `N` bytes.
    fn take_array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let (head, tail) = self
            .input
            .split_first_chunk::<N>()
            .ok_or(Error::UnexpectedEof)?;
        self.input = tail;
        Ok(*head)
    }

    fn take_byte(&mut self) -> Result<u8, Error> {
        let [byte] = self.take_array()?;
        Ok(byte)
    }

    /// Reads a length prefix: always a little-endian `u64`.
    fn take_len(&mut self) -> Result<usize, Error> {
        let len = u64::from_le_bytes(self.take_array()?);
        usize::try_from(len).map_err(|_| Error::LengthOverflow(len))
    }

    /// Reads a length prefix followed by that many bytes.
    ///
    /// The length is checked against the remaining input before anything is
    /// allocated or copied.
    fn take_len_prefixed(&mut self) -> Result<&'de [u8], Error> {
        let len = self.take_len()?;
        self.take(len)
    }

    fn take_str(&mut self) -> Result<&'de str, Error> {
        std::str::from_utf8(self.take_len_prefixed()?).map_err(Error::InvalidUtf8)
    }

    /// Accounts for one sequence element or map entry that consumed no input.
    fn charge_zero_sized(&mut self) -> Result<(), Error> {
        self.zero_sized_left = self
            .zero_sized_left
            .checked_sub(1)
            .ok_or(Error::ZeroSizedLimitExceeded)?;
        Ok(())
    }
}

macro_rules! deserialize_fixed_width {
    ($($method:ident => $visit:ident($ty:ty);)*) => {$(
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
            visitor.$visit(<$ty>::from_le_bytes(self.take_array()?))
        }
    )*};
}

impl<'de> de::Deserializer<'de> for &mut Deserializer<'de> {
    type Error = Error;

    deserialize_fixed_width! {
        deserialize_u8 => visit_u8(u8);
        deserialize_u16 => visit_u16(u16);
        deserialize_u32 => visit_u32(u32);
        deserialize_u64 => visit_u64(u64);
        deserialize_u128 => visit_u128(u128);
        deserialize_i8 => visit_i8(i8);
        deserialize_i16 => visit_i16(i16);
        deserialize_i32 => visit_i32(i32);
        deserialize_i64 => visit_i64(i64);
        deserialize_i128 => visit_i128(i128);
        deserialize_f32 => visit_f32(f32);
        deserialize_f64 => visit_f64(f64);
    }

    fn deserialize_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Error> {
        Err(Error::Unsupported(
            "deserialize_any: the format is not self-describing",
        ))
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Error> {
        Err(Error::Unsupported(
            "deserialize_ignored_any: the format is not self-describing",
        ))
    }

    fn deserialize_identifier<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Error> {
        Err(Error::Unsupported(
            "deserialize_identifier: the format is not self-describing",
        ))
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.take_byte()? {
            0 => visitor.visit_bool(false),
            1 => visitor.visit_bool(true),
            byte => Err(Error::InvalidBool(byte)),
        }
    }

    fn deserialize_char<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        // The first byte of a UTF-8 sequence determines its width.
        let width = match self.input.first() {
            None => return Err(Error::UnexpectedEof),
            Some(0x00..=0x7F) => 1,
            Some(0xC2..=0xDF) => 2,
            Some(0xE0..=0xEF) => 3,
            Some(0xF0..=0xF4) => 4,
            Some(_) => return Err(Error::InvalidChar),
        };
        let decoded = std::str::from_utf8(self.take(width)?)
            .ok()
            .and_then(|text| text.chars().next())
            .ok_or(Error::InvalidChar)?;
        visitor.visit_char(decoded)
    }

    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_borrowed_str(self.take_str()?)
    }

    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_string(self.take_str()?.to_owned())
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_borrowed_bytes(self.take_len_prefixed()?)
    }

    fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_byte_buf(self.take_len_prefixed()?.to_vec())
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.take_byte()? {
            0 => visitor.visit_none(),
            1 => visitor.visit_some(self),
            byte => Err(Error::InvalidOptionTag(byte)),
        }
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_unit()
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_unit()
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let remaining = self.take_len()?;
        visitor.visit_seq(Elements {
            de: self,
            remaining,
        })
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_seq(Fields {
            de: self,
            remaining: len,
        })
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        len: usize,
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.deserialize_tuple(len, visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let remaining = self.take_len()?;
        visitor.visit_map(Entries {
            de: self,
            remaining,
            entry_start: None,
        })
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.deserialize_tuple(fields.len(), visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_enum(self)
    }

    fn is_human_readable(&self) -> bool {
        false
    }
}

/// The fields of a tuple, tuple struct or struct: their number comes from the
/// type, not from the input.
struct Fields<'a, 'de> {
    de: &'a mut Deserializer<'de>,
    remaining: usize,
}

impl<'de> de::SeqAccess<'de> for Fields<'_, 'de> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Error> {
        let Some(remaining) = self.remaining.checked_sub(1) else {
            return Ok(None);
        };
        self.remaining = remaining;
        seed.deserialize(&mut *self.de).map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.remaining)
    }
}

/// The elements of a length-prefixed sequence.
struct Elements<'a, 'de> {
    de: &'a mut Deserializer<'de>,
    remaining: usize,
}

impl<'de> de::SeqAccess<'de> for Elements<'_, 'de> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Error> {
        let Some(remaining) = self.remaining.checked_sub(1) else {
            return Ok(None);
        };
        self.remaining = remaining;
        let before = self.de.input.len();
        let value = seed.deserialize(&mut *self.de)?;
        if self.de.input.len() == before {
            self.de.charge_zero_sized()?;
        }
        Ok(Some(value))
    }

    /// Never more than the number of bytes left, so a corrupted length prefix
    /// cannot make a visitor pre-allocate more elements than the input could
    /// possibly hold.
    fn size_hint(&self) -> Option<usize> {
        Some(self.remaining.min(self.de.input.len()))
    }
}

/// The entries of a length-prefixed map.
struct Entries<'a, 'de> {
    de: &'a mut Deserializer<'de>,
    remaining: usize,
    /// Input length when the entry being read started; `None` between
    /// entries. Used to detect entries that consumed nothing.
    entry_start: Option<usize>,
}

impl Entries<'_, '_> {
    /// Closes the entry that started at `entry_start`, charging it against
    /// the zero-sized budget if it consumed no input.
    fn finish_entry(&mut self, entry_start: Option<usize>) -> Result<(), Error> {
        if entry_start == Some(self.de.input.len()) {
            self.de.charge_zero_sized()?;
        }
        Ok(())
    }
}

impl<'de> de::MapAccess<'de> for Entries<'_, 'de> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Error> {
        let Some(remaining) = self.remaining.checked_sub(1) else {
            return Ok(None);
        };
        self.remaining = remaining;
        // A visitor that skipped the previous value left its entry open.
        let skipped = self.entry_start.take();
        self.finish_entry(skipped)?;
        self.entry_start = Some(self.de.input.len());
        seed.deserialize(&mut *self.de).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        let entry_start = self.entry_start.take();
        let value = seed.deserialize(&mut *self.de)?;
        self.finish_entry(entry_start)?;
        Ok(value)
    }

    /// See [`Elements::size_hint`].
    fn size_hint(&self) -> Option<usize> {
        Some(self.remaining.min(self.de.input.len()))
    }
}

impl<'de> de::EnumAccess<'de> for &mut Deserializer<'de> {
    type Error = Error;
    type Variant = Self;

    fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Result<(V::Value, Self), Error> {
        // The variant is identified by its index: always a little-endian `u32`.
        let index = u32::from_le_bytes(self.take_array()?);
        let variant = seed.deserialize(U32Deserializer::<Error>::new(index))?;
        Ok((variant, self))
    }
}

impl<'de> de::VariantAccess<'de> for &mut Deserializer<'de> {
    type Error = Error;

    fn unit_variant(self) -> Result<(), Error> {
        Ok(())
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Error> {
        seed.deserialize(self)
    }

    fn tuple_variant<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, Error> {
        de::Deserializer::deserialize_tuple(self, len, visitor)
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        de::Deserializer::deserialize_tuple(self, fields.len(), visitor)
    }
}
