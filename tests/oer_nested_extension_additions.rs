//! Nested extension open types must not include the enclosing encoder's bytes.
use rasn::prelude::*;

#[derive(AsnType, Debug, Clone, Decode, Encode, PartialEq)]
#[rasn(automatic_tags)]
#[non_exhaustive]
struct Inner {
    a: u8,
    #[rasn(extension_addition)]
    b: Option<Utf8String>,
}

#[derive(AsnType, Debug, Clone, Decode, Encode, PartialEq)]
#[rasn(automatic_tags)]
#[non_exhaustive]
struct InnerGroup {
    a: u8,
    #[rasn(extension_addition_group)]
    b: Option<Group>,
}

#[derive(AsnType, Debug, Clone, Decode, Encode, PartialEq)]
struct Group {
    b: Utf8String,
}

#[derive(AsnType, Debug, Clone, Decode, Encode, PartialEq)]
#[rasn(automatic_tags)]
#[non_exhaustive]
struct Outer<T> {
    name: Utf8String,
    #[rasn(extension_addition)]
    inner: Option<T>,
}

#[derive(AsnType, Debug, Clone, Decode, Encode, PartialEq)]
#[rasn(automatic_tags)]
#[non_exhaustive]
struct OuterGroup {
    name: Utf8String,
    #[rasn(extension_addition_group)]
    inner: Option<InnerGroup>,
}

#[test]
fn nested_extension_open_types_are_encoded_exactly() {
    // Inner: extension preamble, a, bitmap length, unused bits, bitmap,
    // open-type length, string length, "n".
    let inner = [0x80, 0x02, 0x02, 0x07, 0x80, 0x02, 0x01, b'n'];
    // Outer: extension preamble, "o", bitmap, then exactly the inner open type.
    let mut expected = vec![0x80, 0x01, b'o', 0x02, 0x07, 0x80, 0x08];
    expected.extend(inner);
    let addition = Outer {
        name: "o".into(),
        inner: Some(Inner {
            a: 2,
            b: Some("n".into()),
        }),
    };
    let group = Outer {
        name: "o".into(),
        inner: Some(InnerGroup {
            a: 2,
            b: Some(Group { b: "n".into() }),
        }),
    };
    let outer_group = OuterGroup {
        name: "o".into(),
        inner: group.inner.clone(),
    };
    for codec in [rasn::Codec::Oer, rasn::Codec::Coer] {
        assert_eq!(codec.encode_to_binary(addition.inner.as_ref().unwrap()).unwrap(), inner);
        assert_eq!(codec.encode_to_binary(&addition).unwrap(), expected);
        assert_eq!(codec.encode_to_binary(&group).unwrap(), expected);
        assert_eq!(codec.encode_to_binary(&outer_group).unwrap(), expected);
        assert_eq!(codec.decode_from_binary::<Outer<Inner>>(&expected).unwrap(), addition);
        assert_eq!(codec.decode_from_binary::<Outer<InnerGroup>>(&expected).unwrap(), group);
        assert_eq!(codec.decode_from_binary::<OuterGroup>(&expected).unwrap(), outer_group);
    }
}

#[test]
fn nested_extension_additions_in_sequence_of_round_trip() {
    for codec in [rasn::Codec::Oer, rasn::Codec::Coer] {
        for b in [None, Some("nested".into())] {
            let inner = Inner { a: 2, b };
            let value = Outer {
                name: "outer".into(),
                inner: Some(vec![inner.clone(), inner]),
            };
            let bytes = codec.encode_to_binary(&value).unwrap();
            assert_eq!(
                codec.decode_from_binary::<Outer<SequenceOf<Inner>>>(&bytes).unwrap(),
                value
            );
        }
    }
}
