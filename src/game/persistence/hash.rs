//! [`StateHasher`]: FNV-1a over any `Serialize` value's raw fields, with no
//! text in between. `canonical_hash` streams `sim_state()` through it, so
//! the hash covers exactly what a save keeps, field by field, and a field
//! added to the save is hashed without any change here.
//!
//! Each value is fed as its fixed-width little-endian bytes (floats by their
//! bits). Strings, sequences and maps are fed with their length first, and
//! enums with their variant index, so different values never feed the same
//! bytes. Field and type names are not fed: the structure is fixed by the
//! code, and only values differ between two states.

use serde::ser::{self, Serialize};

const FNV_OFFSET: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

/// A running FNV-1a hash that is also a serde serializer.
pub(crate) struct StateHasher {
    hash: u64,
}

/// The FNV-1a hash of `value`'s fields.
pub(crate) fn hash_of<T: Serialize + ?Sized>(value: &T) -> u64 {
    let mut hasher = StateHasher { hash: FNV_OFFSET };
    value
        .serialize(&mut hasher)
        .expect("hashing a value never fails");
    hasher.hash
}

impl StateHasher {
    fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.hash ^= u64::from(b);
            self.hash = self.hash.wrapping_mul(FNV_PRIME);
        }
    }

    /// A length, or a marker for a compound of unknown length, which then
    /// ends with [`END`].
    fn len(&mut self, len: Option<usize>) {
        match len {
            Some(n) => self.feed(&(n as u64).to_le_bytes()),
            None => self.feed(&[UNKNOWN_LEN]),
        }
    }
}

/// Tag fed for a sequence or map serde gives no length for (none in the
/// save today); each element is then fed after [`MORE`], and the end as
/// [`END`].
const UNKNOWN_LEN: u8 = 0xFF;
const MORE: u8 = 1;
const END: u8 = 0;

/// Never produced: hashing does not fail.
#[derive(Debug)]
pub(crate) struct Never;

impl std::fmt::Display for Never {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("hash error")
    }
}

impl std::error::Error for Never {}

impl ser::Error for Never {
    fn custom<T: std::fmt::Display>(_msg: T) -> Self {
        Never
    }
}

/// A compound value being hashed; `open` is set when its length was not
/// known, so each element is marked and the end is fed.
pub(crate) struct Compound<'a> {
    hasher: &'a mut StateHasher,
    open: bool,
}

impl Compound<'_> {
    fn element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Never> {
        if self.open {
            self.hasher.feed(&[MORE]);
        }
        value.serialize(&mut *self.hasher)
    }

    fn finish(self) -> Result<(), Never> {
        if self.open {
            self.hasher.feed(&[END]);
        }
        Ok(())
    }
}

macro_rules! feed_le {
    ($($name:ident: $ty:ty),*) => {
        $(fn $name(self, v: $ty) -> Result<(), Never> {
            self.feed(&v.to_le_bytes());
            Ok(())
        })*
    };
}

impl<'a> ser::Serializer for &'a mut StateHasher {
    type Ok = ();
    type Error = Never;
    type SerializeSeq = Compound<'a>;
    type SerializeTuple = Compound<'a>;
    type SerializeTupleStruct = Compound<'a>;
    type SerializeTupleVariant = Compound<'a>;
    type SerializeMap = Compound<'a>;
    type SerializeStruct = Compound<'a>;
    type SerializeStructVariant = Compound<'a>;

    feed_le!(
        serialize_i8: i8, serialize_i16: i16, serialize_i32: i32, serialize_i64: i64,
        serialize_i128: i128, serialize_u8: u8, serialize_u16: u16, serialize_u32: u32,
        serialize_u64: u64, serialize_u128: u128
    );

    fn serialize_bool(self, v: bool) -> Result<(), Never> {
        self.feed(&[u8::from(v)]);
        Ok(())
    }
    fn serialize_f32(self, v: f32) -> Result<(), Never> {
        self.feed(&v.to_bits().to_le_bytes());
        Ok(())
    }
    fn serialize_f64(self, v: f64) -> Result<(), Never> {
        self.feed(&v.to_bits().to_le_bytes());
        Ok(())
    }
    fn serialize_char(self, v: char) -> Result<(), Never> {
        self.feed(&u32::from(v).to_le_bytes());
        Ok(())
    }
    fn serialize_str(self, v: &str) -> Result<(), Never> {
        self.serialize_bytes(v.as_bytes())
    }
    fn serialize_bytes(self, v: &[u8]) -> Result<(), Never> {
        self.len(Some(v.len()));
        self.feed(v);
        Ok(())
    }
    fn serialize_none(self) -> Result<(), Never> {
        self.feed(&[0]);
        Ok(())
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), Never> {
        self.feed(&[1]);
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<(), Never> {
        Ok(())
    }
    fn serialize_unit_struct(self, _name: &'static str) -> Result<(), Never> {
        Ok(())
    }
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        index: u32,
        _variant: &'static str,
    ) -> Result<(), Never> {
        self.serialize_u32(index)
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<(), Never> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        index: u32,
        _variant: &'static str,
        value: &T,
    ) -> Result<(), Never> {
        self.feed(&index.to_le_bytes());
        value.serialize(self)
    }
    fn serialize_seq(self, len: Option<usize>) -> Result<Compound<'a>, Never> {
        self.len(len);
        Ok(Compound {
            hasher: self,
            open: len.is_none(),
        })
    }
    fn serialize_tuple(self, _len: usize) -> Result<Compound<'a>, Never> {
        Ok(Compound {
            hasher: self,
            open: false,
        })
    }
    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Compound<'a>, Never> {
        self.serialize_tuple(0)
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Compound<'a>, Never> {
        self.feed(&index.to_le_bytes());
        self.serialize_tuple(0)
    }
    fn serialize_map(self, len: Option<usize>) -> Result<Compound<'a>, Never> {
        self.serialize_seq(len)
    }
    fn serialize_struct(self, _name: &'static str, _len: usize) -> Result<Compound<'a>, Never> {
        self.serialize_tuple(0)
    }
    fn serialize_struct_variant(
        self,
        name: &'static str,
        index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Compound<'a>, Never> {
        self.serialize_tuple_variant(name, index, variant, len)
    }
}

macro_rules! compound {
    ($($trait:ident :: $method:ident),*) => {
        $(impl ser::$trait for Compound<'_> {
            type Ok = ();
            type Error = Never;
            fn $method<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Never> {
                self.element(value)
            }
            fn end(self) -> Result<(), Never> {
                self.finish()
            }
        })*
    };
}

compound!(
    SerializeSeq::serialize_element,
    SerializeTuple::serialize_element,
    SerializeTupleStruct::serialize_field,
    SerializeTupleVariant::serialize_field
);

impl ser::SerializeMap for Compound<'_> {
    type Ok = ();
    type Error = Never;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Never> {
        self.element(key)
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Never> {
        value.serialize(&mut *self.hasher)
    }
    fn end(self) -> Result<(), Never> {
        self.finish()
    }
}

macro_rules! fields {
    ($($trait:ident),*) => {
        $(impl ser::$trait for Compound<'_> {
            type Ok = ();
            type Error = Never;
            fn serialize_field<T: Serialize + ?Sized>(
                &mut self,
                _key: &'static str,
                value: &T,
            ) -> Result<(), Never> {
                self.element(value)
            }
            fn end(self) -> Result<(), Never> {
                self.finish()
            }
        })*
    };
}

fields!(SerializeStruct, SerializeStructVariant);

#[cfg(test)]
mod tests {
    use super::hash_of;

    #[test]
    fn same_value_same_hash_and_order_matters() {
        assert_eq!(hash_of(&(1u32, "ab")), hash_of(&(1u32, "ab")));
        assert_ne!(hash_of(&(1u32, 2u32)), hash_of(&(2u32, 1u32)));
    }

    #[test]
    fn lengths_and_tags_keep_values_apart() {
        // The same bytes split differently across two strings.
        assert_ne!(hash_of(&("ab", "c")), hash_of(&("a", "bc")));
        // A list that ends where the next one starts.
        assert_ne!(
            hash_of(&(vec![1u8, 2], vec![3u8])),
            hash_of(&(vec![1u8], vec![2u8, 3]))
        );
        assert_ne!(hash_of(&None::<u8>), hash_of(&Some(0u8)));
        assert_ne!(hash_of(&Ok::<u8, u8>(0)), hash_of(&Err::<u8, u8>(0)));
    }

    #[test]
    fn floats_hash_by_bits() {
        assert_ne!(hash_of(&0.0f32), hash_of(&-0.0f32));
        assert_eq!(hash_of(&1.5f64), hash_of(&1.5f64));
    }
}
