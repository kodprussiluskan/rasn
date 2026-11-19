//! Encoding Rust structures into JSON Encoding Rules data.

use alloc::string::ToString;

use alloc::collections::BTreeMap;
use serde_json::Map;

use super::{Instructions, Representation, rename, value::Value};
use base64::Engine as _;

pub(crate) type ValueMap = Map<alloc::string::String, serde_json::Value>;

use crate::{
    error::{EncodeError, JerEncodeErrorKind},
    types::{Constraints, Identifier, IntegerType, Tag, variants},
};

use crate::types::RealType;

/// Encodes Rust structures into JSON Encoding Rules data.
pub struct Encoder {
    stack: alloc::vec::Vec<&'static str>,
    constructed_stack: alloc::vec::Vec<BTreeMap<alloc::string::String, Value>>,
    root_value: Option<Value>,
    instructions: Instructions,
    object_pair: bool,
    sequence_array: bool,
}

impl Default for Encoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Encoder {
    /// Creates new default encoder.
    pub fn new() -> Self {
        Self {
            stack: alloc::vec![],
            constructed_stack: alloc::vec![],
            root_value: None,
            instructions: Instructions::NONE,
            object_pair: false,
            sequence_array: false,
        }
    }

    /// Returns the complete encoded JSON value, consuming the encoder.
    ///
    /// Returns an error if a JER OBJECT contains repeated member names. Use
    /// [crate::jer::encode] to serialize those members to JSON text.
    pub fn to_json(self) -> Result<serde_json::Value, EncodeError> {
        self.into_value()?
            .into_json()
            .map_err(|msg| JerEncodeErrorKind::JsonEncoder { msg: msg.into() }.into())
    }

    fn into_value(self) -> Result<Value, EncodeError> {
        self.root_value
            .ok_or_else(|| JerEncodeErrorKind::NoRootValueFound.into())
    }

    /// Returns the complete encoded JSON value formatted to a string, consuming the encoder.
    #[allow(clippy::inherent_to_string)]
    pub fn to_string(self) -> alloc::string::String {
        self.root_value.map_or(<_>::default(), |v| v.to_string())
    }

    fn update_root_or_constructed(&mut self, value: Value) -> Result<(), EncodeError> {
        match self.stack.pop() {
            Some(id) => {
                self.constructed_stack
                    .last_mut()
                    .ok_or_else(|| JerEncodeErrorKind::JsonEncoder {
                        msg: "Internal stack mismatch!".into(),
                    })?
                    .insert(id.to_string(), value);
            }
            None => {
                self.root_value = Some(value);
            }
        };
        Ok(())
    }
}

impl crate::Encoder<'_> for Encoder {
    type Ok = ();

    type Error = EncodeError;
    type AnyEncoder<'this, const R: usize, const E: usize> = Encoder;

    fn with_jer<T>(
        &mut self,
        instructions: Instructions,
        encode: impl FnOnce(&mut Self) -> Result<T, Self::Error>,
    ) -> Result<T, Self::Error> {
        let previous = self.instructions;
        self.instructions = previous.inherit(instructions);
        let result = encode(self);
        self.instructions = previous;
        result
    }

    fn encode_any(
        &mut self,
        t: crate::types::Tag,
        value: &crate::types::Any,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.encode_octet_string(
            t,
            &Constraints::default(),
            value.as_bytes(),
            Identifier::EMPTY,
        )
    }

    fn encode_bool(&mut self, _: Tag, value: bool, _: Identifier) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::Bool(value))
    }

    fn encode_bit_string(
        &mut self,
        _t: Tag,
        constraints: &crate::types::Constraints,
        value: &crate::types::BitStr,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        let mut bitvec = value.to_bitvec();
        bitvec.force_align();
        let bytes = bitvec
            .into_vec()
            .iter()
            .fold(alloc::string::String::new(), |mut acc, bit| {
                acc.push_str(&alloc::format!("{bit:02X?}"));
                acc
            });
        // ITU-T X.697 (02/2021) §7.2.1 a): an extensible size constraint is not
        // JER-visible, so that only a size without an extension marker is fixed.
        let fixed = !constraints.extensible()
            && constraints.size().is_some_and(|s| s.constraint.is_fixed());
        let json_value = if fixed {
            Value::String(bytes)
        } else {
            let mut value_map = BTreeMap::new();
            value_map.insert("value".into(), Value::String(bytes));
            value_map.insert("length".into(), Value::Number(value.len().into()));
            Value::Object(value_map.into_iter().collect())
        };
        self.update_root_or_constructed(json_value)
    }

    fn encode_enumerated<E: crate::types::Enumerated>(
        &mut self,
        _: Tag,
        value: &E,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        let instructions = core::mem::take(&mut self.instructions).inherit(E::JER_INSTRUCTIONS);
        let text = rename(instructions.text.unwrap_or_default(), value.identifier());
        self.update_root_or_constructed(Value::String(text.into()))
    }

    fn encode_object_identifier(
        &mut self,
        _t: Tag,
        value: &[u32],
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            value
                .iter()
                .map(|arc| alloc::format!("{arc}"))
                .collect::<alloc::vec::Vec<alloc::string::String>>()
                .join("."),
        ))
    }

    fn encode_relative_oid(
        &mut self,
        tag: Tag,
        value: &[u32],
        identifier: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.encode_object_identifier(tag, value, identifier)
    }

    fn encode_integer<I: IntegerType>(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &I,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        if let Some(as_i64) = value.to_i64() {
            self.update_root_or_constructed(Value::Number(as_i64.into()))
        } else if let Some(as_u64) = value.to_u64() {
            self.update_root_or_constructed(Value::Number(as_u64.into()))
        } else {
            Err(JerEncodeErrorKind::ExceedsSupportedIntSize {
                value: value.to_bigint().unwrap_or_default(),
            }
            .into())
        }
    }

    fn encode_real<R: RealType>(
        &mut self,
        _t: Tag,
        _c: &Constraints,
        value: &R,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        use num_traits::{ToPrimitive, Zero, float::FloatCore};

        let as_float = value
            .try_to_float()
            .ok_or(JerEncodeErrorKind::ExceedsSupportedRealRange)?;

        if as_float.is_infinite() {
            if as_float.is_sign_positive() {
                self.update_root_or_constructed(Value::String("INF".into()))
            } else {
                self.update_root_or_constructed(Value::String("-INF".into()))
            }
        } else if as_float.is_nan() {
            self.update_root_or_constructed(Value::String("NAN".into()))
        } else if as_float.is_zero() && as_float.is_sign_negative() {
            self.update_root_or_constructed(Value::String("-0".into()))
        } else if let Some(number) = as_float.to_f64().and_then(serde_json::Number::from_f64) {
            self.update_root_or_constructed(Value::Number(number))
        } else {
            Err(JerEncodeErrorKind::ExceedsSupportedRealRange.into())
        }
    }

    fn encode_null(&mut self, _: Tag, _: Identifier) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::Null)
    }

    fn encode_octet_string(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &[u8],
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        if core::mem::take(&mut self.instructions).representation == Some(Representation::Base64) {
            let encoded = base64::engine::general_purpose::STANDARD.encode(value);
            return self.update_root_or_constructed(Value::String(encoded));
        }
        self.update_root_or_constructed(Value::String(value.iter().fold(
            alloc::string::String::new(),
            |mut acc, bit| {
                acc.push_str(&alloc::format!("{bit:02X?}"));
                acc
            },
        )))
    }

    fn encode_general_string(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &crate::types::GeneralString,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            alloc::string::String::from_utf8(value.to_vec())
                .map_err(|e| JerEncodeErrorKind::InvalidCharacter { error: e })?,
        ))
    }

    fn encode_graphic_string(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &crate::types::GraphicString,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            alloc::string::String::from_utf8(value.to_vec())
                .map_err(|e| JerEncodeErrorKind::InvalidCharacter { error: e })?,
        ))
    }

    fn encode_utf8_string(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &str,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(value.into()))
    }

    fn encode_visible_string(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &crate::types::VisibleString,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            alloc::string::String::from_utf8(value.as_iso646_bytes().to_vec())
                .map_err(|e| JerEncodeErrorKind::InvalidCharacter { error: e })?,
        ))
    }

    fn encode_ia5_string(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &crate::types::Ia5String,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            alloc::string::String::from_utf8(value.as_iso646_bytes().to_vec())
                .map_err(|e| JerEncodeErrorKind::InvalidCharacter { error: e })?,
        ))
    }

    fn encode_printable_string(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &crate::types::PrintableString,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            alloc::string::String::from_utf8(value.as_bytes().to_vec())
                .map_err(|e| JerEncodeErrorKind::InvalidCharacter { error: e })?,
        ))
    }

    fn encode_numeric_string(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &crate::types::NumericString,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            alloc::string::String::from_utf8(value.as_bytes().to_vec())
                .map_err(|e| JerEncodeErrorKind::InvalidCharacter { error: e })?,
        ))
    }

    fn encode_teletex_string(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        _value: &crate::types::TeletexString,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        todo!()
    }

    fn encode_bmp_string(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &crate::types::BmpString,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            alloc::string::String::from_utf8(value.to_bytes())
                .map_err(|e| JerEncodeErrorKind::InvalidCharacter { error: e })?,
        ))
    }

    fn encode_generalized_time(
        &mut self,
        _t: Tag,
        value: &crate::types::GeneralizedTime,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            alloc::string::String::from_utf8(
                crate::ber::enc::Encoder::datetime_to_canonical_generalized_time_bytes(value),
            )
            .map_err(|e| JerEncodeErrorKind::InvalidCharacter { error: e })?,
        ))
    }

    fn encode_utc_time(
        &mut self,
        _t: Tag,
        value: &crate::types::UtcTime,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            alloc::string::String::from_utf8(
                crate::ber::enc::Encoder::datetime_to_canonical_utc_time_bytes(value),
            )
            .map_err(|e| JerEncodeErrorKind::InvalidCharacter { error: e })?,
        ))
    }

    fn encode_date(
        &mut self,
        _t: Tag,
        value: &crate::types::Date,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::String(
            alloc::string::String::from_utf8(crate::ber::enc::Encoder::naivedate_to_date_bytes(
                value,
            ))
            .map_err(|e| JerEncodeErrorKind::InvalidCharacter { error: e })?,
        ))
    }

    fn encode_explicit_prefix<V: crate::Encode>(
        &mut self,
        _: Tag,
        value: &V,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        value.encode(self)
    }

    fn encode_sequence<'b, const RL: usize, const EL: usize, C, F>(
        &'b mut self,
        __t: Tag,
        encoder_scope: F,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error>
    where
        C: crate::types::Constructed<RL, EL>,
        F: FnOnce(&mut Self::AnyEncoder<'b, RL, EL>) -> Result<(), Self::Error>,
    {
        let instructions = core::mem::take(&mut self.instructions);
        let object_pair = core::mem::take(&mut self.object_pair);
        if object_pair
            && (RL != 2
                || EL != 0
                || C::IS_EXTENSIBLE
                || C::FIELDS.iter().any(|field| field.presence.is_optional_or_default()))
        {
            return Err(object_pair_error());
        }
        let field_names = C::FIELDS
            .iter()
            .chain(C::EXTENDED_FIELDS.iter().flat_map(|fields| fields.iter()))
            .map(|field| rename(instructions.names, field.name))
            .collect::<alloc::vec::Vec<_>>();
        self.stack.extend(field_names.iter().rev().copied());
        self.constructed_stack.push(BTreeMap::new());
        let array = instructions.representation == Some(Representation::Array);
        let previous = core::mem::replace(&mut self.sequence_array, array);
        let result = (encoder_scope)(self);
        self.sequence_array = previous;
        result?;
        let mut value_map = self
            .constructed_stack
            .pop()
            .ok_or_else(|| JerEncodeErrorKind::JsonEncoder {
                msg: "Internal stack mismatch!".into(),
            })?;
        let value = if object_pair || array {
            let mut slots = alloc::vec::Vec::new();
            for (index, name) in field_names.into_iter().enumerate() {
                let value = value_map.remove(name);
                let width = index
                    .checked_sub(RL)
                    .and_then(|extension| C::JER_EXTENSION_GROUPS[extension]);
                match (width, value) {
                    (Some(_), Some(Value::Array(group))) => slots.extend(group),
                    (Some(width), None) => slots.extend(core::iter::repeat_n(Value::Null, width)),
                    (None, value) => slots.push(value.unwrap_or(Value::Null)),
                    (Some(_), Some(_)) => {
                        return Err(JerEncodeErrorKind::JsonEncoder {
                            msg: "invalid JER ARRAY extension addition group".into(),
                        }
                        .into());
                    }
                }
            }
            Value::Array(slots)
        } else {
            Value::Object(value_map.into_iter().collect())
        };
        self.update_root_or_constructed(value)
    }

    fn encode_sequence_of<E: crate::Encode>(
        &mut self,
        _t: Tag,
        value: &[E],
        _c: &crate::types::Constraints,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        self.update_root_or_constructed(Value::Array(value.iter().try_fold(alloc::vec![], |mut acc, v| {
            let mut item_encoder = Self::new();
            v.encode(&mut item_encoder)
                .and(item_encoder.into_value().map(|rv| acc.push(rv)).map(|_| acc))
        })?))
    }

    fn encode_set<'b, const RL: usize, const EL: usize, C, F>(
        &'b mut self,
        tag: Tag,
        value: F,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error>
    where
        C: crate::types::Constructed<RL, EL>,
        F: FnOnce(&mut Self::AnyEncoder<'b, RL, EL>) -> Result<(), Self::Error>,
    {
        if self.object_pair {
            return Err(object_pair_error());
        }
        self.encode_sequence::<RL, EL, C, F>(tag, value, Identifier::EMPTY)
    }

    fn encode_set_of<E: crate::Encode + Eq + core::hash::Hash>(
        &mut self,
        _t: Tag,
        value: &crate::types::SetOf<E>,
        _c: &crate::types::Constraints,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        let object = core::mem::take(&mut self.instructions).representation == Some(Representation::Object);
        let mut items = alloc::vec::Vec::with_capacity(value.len());
        for item in value.iter() {
            let mut encoder = Self::new();
            encoder.object_pair = object;
            item.encode(&mut encoder)?;
            if encoder.object_pair {
                return Err(object_pair_error());
            }
            items.push(encoder.into_value()?);
        }
        let value = if object {
            let entries = items
                .into_iter()
                .map(|item| {
                    let Value::Array(pair) = item else {
                        return Err(object_pair_error());
                    };
                    let Ok([Value::String(key), value]) = <[_; 2]>::try_from(pair) else {
                        return Err(object_pair_error());
                    };
                    Ok((key, value))
                })
                .collect::<Result<_, EncodeError>>()?;
            Value::Object(entries)
        } else {
            Value::Array(items)
        };
        self.update_root_or_constructed(value)
    }

    fn encode_some<E: crate::Encode>(
        &mut self,
        value: &E,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        value.encode(self)
    }

    fn encode_some_with_tag_and_constraints<E: crate::Encode>(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: &E,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        value.encode(self)
    }

    fn encode_none<E: crate::Encode>(&mut self, _: Identifier) -> Result<Self::Ok, Self::Error> {
        self.stack.pop();
        Ok(())
    }

    fn encode_none_with_tag(&mut self, _t: Tag, _: Identifier) -> Result<Self::Ok, Self::Error> {
        self.stack.pop();
        Ok(())
    }

    fn encode_choice<E: crate::Encode + crate::types::Choice>(
        &mut self,
        _c: &crate::types::Constraints,
        tag: Tag,
        encode_fn: impl FnOnce(&mut Self) -> Result<Tag, Self::Error>,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        let instructions = core::mem::take(&mut self.instructions).inherit(E::JER_INSTRUCTIONS);
        if instructions.representation == Some(Representation::Unwrapped) {
            let mut inner = Self::new();
            encode_fn(&mut inner)?;
            return self.update_root_or_constructed(inner.into_value()?);
        }
        let variants = variants::Variants::from_slice(
            &[E::VARIANTS, E::EXTENDED_VARIANTS.unwrap_or(&[])].concat(),
        );

        let identifier = variants
            .iter()
            .enumerate()
            .find_map(|(i, &variant_tag)| {
                (tag == variant_tag)
                    .then_some(E::IDENTIFIERS.get(i))
                    .flatten()
            })
            .ok_or_else(|| crate::error::EncodeError::variant_not_in_choice(self.codec()))?;

        if variants.is_empty() {
            self.update_root_or_constructed(Value::Object(alloc::vec![]))
        } else {
            self.constructed_stack.push(BTreeMap::new());
            self.stack.push(rename(instructions.names, identifier));
            (encode_fn)(self)?;
            let value_map =
                self.constructed_stack
                    .pop()
                    .ok_or_else(|| JerEncodeErrorKind::JsonEncoder {
                        msg: "Internal stack mismatch!".into(),
                    })?;
            self.update_root_or_constructed(Value::Object(value_map.into_iter().collect()))
        }
    }

    fn encode_extension_addition<E: crate::Encode>(
        &mut self,
        _t: Tag,
        _c: &crate::types::Constraints,
        value: E,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error> {
        value.encode(self)
    }

    fn encode_extension_addition_group<const RL: usize, const EL: usize, E>(
        &mut self,
        value: Option<&E>,
        _: Identifier,
    ) -> Result<Self::Ok, Self::Error>
    where
        E: crate::Encode + crate::types::Constructed<RL, EL>,
    {
        if self.sequence_array
            && let Some(value) = value
        {
            let mut encoder = Self::new();
            encoder.instructions = Instructions::ARRAY;
            value.encode(&mut encoder)?;
            return self.update_root_or_constructed(encoder.into_value()?);
        }
        match value {
            Some(v) => v.encode(self),
            None => self.encode_none::<E>(Identifier::EMPTY),
        }
    }

    fn codec(&self) -> crate::Codec {
        crate::Codec::Jer
    }
}

fn object_pair_error() -> EncodeError {
    JerEncodeErrorKind::JsonEncoder {
        msg: "JER OBJECT requires an unextensible SEQUENCE with two required components and a string key".into(),
    }
    .into()
}
