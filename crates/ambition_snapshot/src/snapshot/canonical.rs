//! Canonical serialization of immutable preparation data.

use serde::ser::{self, Serialize};

mod value;
pub use value::PreparedValue;

/// An immutable prepared value could not be serialized.
#[derive(Clone, Debug)]
pub struct Error(String);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
impl ser::Error for Error {
    fn custom<T: std::fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

/// Encode all serialized fields with stable type tags and map order.
/// Float values use the snapshot float policy. This has no decode path.
pub fn encode<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, Error> {
    let mut out = b"ambition-prepared-value-v1\0".to_vec();
    field(&mut out, |out| value.serialize(Encoder { out }))?;
    Ok(out)
}

// Every nested value is a length-prefixed field. The encoder writes each value
// once, into one buffer, and fills its length in afterwards, so a deep value is
// not copied again by each level that contains it.

/// Write `value` as a field: its length, then its bytes.
fn field(
    out: &mut Vec<u8>,
    value: impl FnOnce(&mut Vec<u8>) -> Result<(), Error>,
) -> Result<(), Error> {
    let at = out.len();
    out.extend_from_slice(&[0; 8]);
    value(out)?;
    let length = (out.len() - at - 8) as u64;
    out[at..at + 8].copy_from_slice(&length.to_le_bytes());
    Ok(())
}
fn bytes_field(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    out.extend_from_slice(bytes);
}
fn atom(out: &mut Vec<u8>, tag: u8, bytes: &[u8]) {
    out.push(tag);
    bytes_field(out, bytes);
}
fn variant(out: &mut Vec<u8>, tag: u8, name: &str, index: u32, variant: &str) {
    atom(out, tag, name.as_bytes());
    out.extend_from_slice(&index.to_le_bytes());
    bytes_field(out, variant.as_bytes());
}

struct Encoder<'a> {
    out: &'a mut Vec<u8>,
}

/// A sequence, tuple or struct: its head, its field count, then each field.
struct Compound<'a> {
    out: &'a mut Vec<u8>,
    count_at: usize,
    count: u64,
}
impl<'a> Compound<'a> {
    fn new(out: &'a mut Vec<u8>) -> Self {
        let count_at = out.len();
        out.extend_from_slice(&[0; 8]);
        Self { out, count_at, count: 0 }
    }
    fn push<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.count += 1;
        field(self.out, |out| value.serialize(Encoder { out }))
    }
    fn finish(self) {
        self.out[self.count_at..self.count_at + 8].copy_from_slice(&self.count.to_le_bytes());
    }
}

/// Entries are written as they come and put in byte order at the end.
struct Map<'a> {
    out: &'a mut Vec<u8>,
    start: usize,
    entries: Vec<(std::ops::Range<usize>, std::ops::Range<usize>)>,
    key: Option<std::ops::Range<usize>>,
}

impl<'a> ser::Serializer for Encoder<'a> {
    type Ok = ();
    type Error = Error;
    type SerializeSeq = Compound<'a>;
    type SerializeTuple = Compound<'a>;
    type SerializeTupleStruct = Compound<'a>;
    type SerializeTupleVariant = Compound<'a>;
    type SerializeMap = Map<'a>;
    type SerializeStruct = Compound<'a>;
    type SerializeStructVariant = Compound<'a>;
    fn serialize_bool(self, v: bool) -> Result<(), Error> {
        atom(self.out, 0, &[u8::from(v)]);
        Ok(())
    }
    fn serialize_i8(self, v: i8) -> Result<(), Error> {
        atom(self.out, 1, &v.to_le_bytes());
        Ok(())
    }
    fn serialize_i16(self, v: i16) -> Result<(), Error> {
        atom(self.out, 2, &v.to_le_bytes());
        Ok(())
    }
    fn serialize_i32(self, v: i32) -> Result<(), Error> {
        atom(self.out, 3, &v.to_le_bytes());
        Ok(())
    }
    fn serialize_i64(self, v: i64) -> Result<(), Error> {
        atom(self.out, 4, &v.to_le_bytes());
        Ok(())
    }
    fn serialize_i128(self, v: i128) -> Result<(), Error> {
        atom(self.out, 5, &v.to_le_bytes());
        Ok(())
    }
    fn serialize_u8(self, v: u8) -> Result<(), Error> {
        atom(self.out, 6, &v.to_le_bytes());
        Ok(())
    }
    fn serialize_u16(self, v: u16) -> Result<(), Error> {
        atom(self.out, 7, &v.to_le_bytes());
        Ok(())
    }
    fn serialize_u32(self, v: u32) -> Result<(), Error> {
        atom(self.out, 8, &v.to_le_bytes());
        Ok(())
    }
    fn serialize_u64(self, v: u64) -> Result<(), Error> {
        atom(self.out, 9, &v.to_le_bytes());
        Ok(())
    }
    fn serialize_u128(self, v: u128) -> Result<(), Error> {
        atom(self.out, 10, &v.to_le_bytes());
        Ok(())
    }
    fn serialize_f32(self, v: f32) -> Result<(), Error> {
        self.out.push(11);
        field(self.out, |out| {
            super::put_f32(out, v);
            Ok(())
        })
    }
    fn serialize_f64(self, v: f64) -> Result<(), Error> {
        let bits = if v.is_nan() {
            f64::NAN.to_bits()
        } else {
            v.to_bits()
        };
        atom(self.out, 12, &bits.to_le_bytes());
        Ok(())
    }
    fn serialize_char(self, v: char) -> Result<(), Error> {
        atom(self.out, 13, &(v as u32).to_le_bytes());
        Ok(())
    }
    fn serialize_str(self, v: &str) -> Result<(), Error> {
        atom(self.out, 14, v.as_bytes());
        Ok(())
    }
    fn serialize_bytes(self, v: &[u8]) -> Result<(), Error> {
        atom(self.out, 15, v);
        Ok(())
    }
    fn serialize_none(self) -> Result<(), Error> {
        self.out.push(16);
        Ok(())
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Result<(), Error> {
        self.out.push(17);
        field(self.out, |out| v.serialize(Encoder { out }))
    }
    fn serialize_unit(self) -> Result<(), Error> {
        self.out.push(18);
        Ok(())
    }
    fn serialize_unit_struct(self, name: &'static str) -> Result<(), Error> {
        atom(self.out, 19, name.as_bytes());
        Ok(())
    }
    fn serialize_unit_variant(
        self,
        name: &'static str,
        index: u32,
        name_variant: &'static str,
    ) -> Result<(), Error> {
        variant(self.out, 20, name, index, name_variant);
        Ok(())
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        atom(self.out, 21, name.as_bytes());
        field(self.out, |out| value.serialize(Encoder { out }))
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        index: u32,
        name_variant: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        variant(self.out, 22, name, index, name_variant);
        field(self.out, |out| value.serialize(Encoder { out }))
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Compound<'a>, Error> {
        self.out.push(23);
        Ok(Compound::new(self.out))
    }
    fn serialize_tuple(self, _: usize) -> Result<Compound<'a>, Error> {
        self.out.push(24);
        Ok(Compound::new(self.out))
    }
    fn serialize_tuple_struct(self, name: &'static str, _: usize) -> Result<Compound<'a>, Error> {
        atom(self.out, 25, name.as_bytes());
        Ok(Compound::new(self.out))
    }
    fn serialize_tuple_variant(
        self,
        name: &'static str,
        index: u32,
        name_variant: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, Error> {
        variant(self.out, 26, name, index, name_variant);
        Ok(Compound::new(self.out))
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Map<'a>, Error> {
        self.out.push(27);
        let start = self.out.len();
        Ok(Map {
            out: self.out,
            start,
            entries: vec![],
            key: None,
        })
    }
    fn serialize_struct(self, name: &'static str, _: usize) -> Result<Compound<'a>, Error> {
        atom(self.out, 28, name.as_bytes());
        Ok(Compound::new(self.out))
    }
    fn serialize_struct_variant(
        self,
        name: &'static str,
        index: u32,
        name_variant: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, Error> {
        variant(self.out, 29, name, index, name_variant);
        Ok(Compound::new(self.out))
    }
    fn is_human_readable(&self) -> bool {
        false
    }
}
impl ser::SerializeSeq for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.push(value)
    }
    fn end(self) -> Result<(), Error> {
        self.finish();
        Ok(())
    }
}
impl ser::SerializeTuple for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.push(value)
    }
    fn end(self) -> Result<(), Error> {
        self.finish();
        Ok(())
    }
}
impl ser::SerializeTupleStruct for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.push(value)
    }
    fn end(self) -> Result<(), Error> {
        self.finish();
        Ok(())
    }
}
impl ser::SerializeTupleVariant for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.push(value)
    }
    fn end(self) -> Result<(), Error> {
        self.finish();
        Ok(())
    }
}
impl ser::SerializeStruct for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        self.push(&(name, value))
    }
    fn end(self) -> Result<(), Error> {
        self.finish();
        Ok(())
    }
}
impl ser::SerializeStructVariant for Compound<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        self.push(&(name, value))
    }
    fn end(self) -> Result<(), Error> {
        self.finish();
        Ok(())
    }
}
impl ser::SerializeMap for Map<'_> {
    type Ok = ();
    type Error = Error;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Error> {
        if self.key.is_some() {
            return Err(ser::Error::custom("map key has no value"));
        }
        let at = self.out.len();
        key.serialize(Encoder { out: self.out })?;
        self.key = Some(at..self.out.len());
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        let key = self
            .key
            .take()
            .ok_or_else(|| <Error as ser::Error>::custom("map value has no key"))?;
        let at = self.out.len();
        value.serialize(Encoder { out: self.out })?;
        self.entries.push((key, at..self.out.len()));
        Ok(())
    }
    fn end(mut self) -> Result<(), Error> {
        if self.key.is_some() {
            return Err(ser::Error::custom("map key has no value"));
        }
        let written = self.out.split_off(self.start);
        let base = self.start;
        let bytes = |range: &std::ops::Range<usize>| &written[range.start - base..range.end - base];
        self.entries
            .sort_unstable_by(|a, b| (bytes(&a.0), bytes(&a.1)).cmp(&(bytes(&b.0), bytes(&b.1))));
        self.out.reserve(written.len() + 8 + 16 * self.entries.len());
        self.out
            .extend_from_slice(&(self.entries.len() as u64).to_le_bytes());
        for (key, value) in &self.entries {
            bytes_field(self.out, bytes(key));
            bytes_field(self.out, bytes(value));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn unordered_registry_rows_have_the_same_projection_as_ordered_rows() {
        let ordered: std::collections::BTreeMap<_, _> = (0..32)
            .map(|id| (format!("actor-{id}"), (id, id as f32 * 1.5)))
            .collect();
        let unordered: std::collections::HashMap<_, _> = ordered
            .iter()
            .rev()
            .map(|(id, row)| (id.clone(), *row))
            .collect();
        assert_eq!(encode(&ordered).unwrap(), encode(&unordered).unwrap());
    }

    #[test]
    fn float_projection_keeps_signed_zero_and_normalizes_nan_payloads() {
        assert_ne!(encode(&0.0_f32).unwrap(), encode(&-0.0_f32).unwrap());
        assert_ne!(
            encode(&f32::INFINITY).unwrap(),
            encode(&f32::NEG_INFINITY).unwrap()
        );
        assert_eq!(
            encode(&f32::NAN).unwrap(),
            encode(&f32::from_bits(0xffc0_0021)).unwrap()
        );
        assert_ne!(encode(&0.0_f64).unwrap(), encode(&-0.0_f64).unwrap());
        assert_ne!(encode(&f64::INFINITY).unwrap(), encode(&f64::NAN).unwrap());
        assert_eq!(
            encode(&f64::NAN).unwrap(),
            encode(&f64::from_bits(0xfff8_0000_0000_0021)).unwrap()
        );
    }

    #[test]
    fn adjacent_names_cannot_change_their_field_boundaries() {
        assert_ne!(encode(&("ab", "c")).unwrap(), encode(&("a", "bc")).unwrap());
        assert_ne!(encode(&Some(0_u32)).unwrap(), encode(&None::<u32>).unwrap());
    }
}
