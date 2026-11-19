use rasn::prelude::*;

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
#[rasn(delegate, jer(base64))]
struct Base64(OctetString);

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
#[rasn(delegate, jer(default))]
struct Hex(Base64);

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
#[rasn(automatic_tags, jer(name("encoded", "base64 value")))]
struct Bytes {
    encoded: Base64,
    hex: Hex,
}

#[derive(AsnType, Decode, Encode, Debug, PartialEq, Eq, Hash)]
struct Pair {
    key: Utf8String,
    value: u8,
}

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
#[rasn(delegate, jer(object))]
struct Pairs(SetOf<Pair>);

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
#[rasn(jer(array))]
struct Tuple {
    first: Option<bool>,
    second: u8,
    third: Option<Utf8String>,
}

#[derive(AsnType, Decode, Encode, Debug, Clone, Copy, PartialEq)]
#[rasn(enumerated, jer(text("Red", "Rouge")))]
enum Color {
    Red,
    Green,
}

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
#[rasn(choice, jer(unwrapped))]
enum Variant {
    Color(Color),
    Integer(u8),
}

#[test]
fn base64_and_name_with_local_cancellation() {
    let bytes = Bytes {
        encoded: Base64(vec![255].into()),
        hex: Hex(Base64(vec![255].into())),
    };
    let json = r#"{"base64 value":"/w==","hex":"FF"}"#;
    assert_eq!(rasn::jer::encode(&bytes).unwrap(), json);
    assert_eq!(rasn::jer::decode::<Bytes>(json).unwrap(), bytes);
    assert_eq!(
        rasn::der::encode(&bytes.encoded).unwrap(),
        rasn::der::encode(&bytes.hex).unwrap()
    );
    assert!(rasn::jer::decode::<Base64>(r#""invalid!""#).is_err());
    assert_eq!(rasn::jer::decode::<Base64>(r#""/w\r\n==""#).unwrap(), bytes.encoded);
}

#[test]
fn object_preserves_all_entries_even_when_nested() {
    let input = r#"[{"a":1,"a":2,"a":1}]"#;
    let result: Vec<Pairs> = rasn::jer::decode(input).unwrap();
    assert_eq!(result[0].0.len(), 3);
    assert_eq!(result[0].0.iter().filter(|pair| pair.value == 1).count(), 2);
    assert_eq!(rasn::jer::encode(&result).unwrap(), input);
    let mut encoder = rasn::jer::enc::Encoder::new();
    result.encode(&mut encoder).unwrap();
    assert!(encoder.to_json().is_err());
    let normal = rasn::jer::encode(&result[0].0).unwrap();
    assert_eq!(
        normal,
        r#"[{"key":"a","value":1},{"key":"a","value":2},{"key":"a","value":1}]"#
    );
    assert_eq!(rasn::jer::decode::<SetOf<Pair>>(&normal).unwrap(), result[0].0);
}

#[test]
fn array_optional_slots_and_trailing_nulls() {
    let value = Tuple {
        first: None,
        second: 42,
        third: None,
    };
    assert_eq!(rasn::jer::encode(&value).unwrap(), "[null,42,null]");
    assert_eq!(rasn::jer::decode::<Tuple>("[null,42]").unwrap(), value);
    assert!(rasn::jer::decode::<Tuple>("[null,null]").is_err());
}

#[test]
fn unwrapped_dispatch_and_enum_text() {
    for (value, json) in [(Variant::Color(Color::Red), r#""Rouge""#), (Variant::Integer(3), "3")] {
        assert_eq!(rasn::jer::encode(&value).unwrap(), json);
        assert_eq!(rasn::jer::decode::<Variant>(json).unwrap(), value);
    }
    assert!(rasn::jer::decode::<Variant>(r#""Red""#).is_err());
}

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
#[rasn(automatic_tags)]
struct Group {
    number: u8,
    message: Option<Utf8String>,
}

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
#[non_exhaustive]
#[rasn(automatic_tags, jer(array))]
struct Extended {
    root: bool,
    #[rasn(extension_addition_group)]
    group: Option<Group>,
    #[rasn(extension_addition)]
    tail: Option<bool>,
}

#[test]
fn array_flattens_groups_and_reserves_slots_when_group_is_absent() {
    let mut value = Extended {
        root: true,
        group: Some(Group {
            number: 42,
            message: None,
        }),
        tail: Some(false),
    };
    let present = "[true,42,null,false]";
    assert_eq!(rasn::jer::encode(&value).unwrap(), present);
    assert_eq!(rasn::jer::decode::<Extended>(present).unwrap(), value);

    value.group = None;
    let absent = "[true,null,null,false]";
    assert_eq!(rasn::jer::encode(&value).unwrap(), absent);
    assert_eq!(rasn::jer::decode::<Extended>(absent).unwrap(), value);
}

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
struct Left {
    #[rasn(identifier = "a")]
    optional: Option<u8>,
}

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
struct Right {
    #[rasn(identifier = "a")]
    optional: Option<u8>,
    required: bool,
}

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
#[rasn(automatic_tags, choice, jer(unwrapped))]
enum ObjectVariant {
    Left(Left),
    Right(Right),
}

#[test]
fn unwrapped_objects_dispatch_by_required_member() {
    let left = ObjectVariant::Left(Left { optional: Some(1) });
    let right = ObjectVariant::Right(Right {
        optional: Some(1),
        required: true,
    });
    assert_eq!(rasn::jer::decode::<ObjectVariant>(r#"{"a":1}"#).unwrap(), left);
    assert_eq!(
        rasn::jer::decode::<ObjectVariant>(r#"{"a":1,"required":true}"#).unwrap(),
        right
    );
}

#[derive(AsnType, Decode, Encode, Debug, PartialEq)]
#[rasn(choice, tag(explicit(0)), jer(unwrapped))]
enum ExplicitVariant {
    Number(u8),
    Flag(bool),
}

#[test]
fn explicit_tag_keeps_unwrapped_choice_instruction() {
    let value = ExplicitVariant::Number(5);
    assert_eq!(rasn::jer::encode(&value).unwrap(), "5");
    assert_eq!(rasn::jer::decode::<ExplicitVariant>("5").unwrap(), value);
}
