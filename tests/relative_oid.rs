use rasn::{
    AsnType, Decode, Decoder, Encode,
    types::{RelativeOid, Tag},
};

#[test]
fn relative_oid_wire_encodings() {
    // X.690 §8.20.5: each arc is encoded independently, including the first.
    let value = RelativeOid::new(vec![8571, 3, 2]).unwrap();
    assert_eq!(RelativeOid::TAG, Tag::RELATIVE_OID);
    let ber = [0x0d, 0x04, 0xc2, 0x7b, 0x03, 0x02];
    let length_and_contents = [0x04, 0xc2, 0x7b, 0x03, 0x02];
    macro_rules! check {
        ($codec:ident, $bytes:expr) => {{
            assert_eq!(rasn::$codec::encode(&value).unwrap(), $bytes);
            assert_eq!(rasn::$codec::decode::<RelativeOid>(&$bytes).unwrap(), value);
        }};
    }
    check!(ber, ber);
    check!(cer, ber);
    check!(der, ber);
    check!(aper, length_and_contents);
    check!(uper, length_and_contents);
    assert_eq!(rasn::jer::encode(&value).unwrap(), r#""8571.3.2""#);
    assert_eq!(
        rasn::jer::decode::<RelativeOid>(r#""8571.3.2""#).unwrap(),
        value
    );
    assert_eq!(
        rasn::jer::decode::<RelativeOid>(r#""first(8571).3.2""#).unwrap(),
        value
    );
    assert!(rasn::jer::decode::<RelativeOid>(r#""C27B0302""#).is_err());
    let xml = rasn::xer::encode(&value).unwrap();
    assert_eq!(rasn::xer::decode::<RelativeOid>(&xml).unwrap(), value);
    assert!(
        core::str::from_utf8(&xml)
            .unwrap()
            .contains("<RELATIVE_OID>8571.3.2</RELATIVE_OID>")
    );
    let avn = rasn::avn::encode(&value).unwrap();
    assert_eq!(rasn::avn::decode::<RelativeOid>(&avn).unwrap(), value);
    check!(oer, length_and_contents);
    check!(coer, length_and_contents);
}

#[test]
fn relative_oid_arc_boundaries_and_invalid_values() {
    for arcs in [vec![0], vec![40], vec![127, 128, 16383, 16384, u32::MAX]] {
        let value = RelativeOid::new(arcs).unwrap();
        assert_eq!(
            rasn::coer::decode::<RelativeOid>(&rasn::coer::encode(&value).unwrap()).unwrap(),
            value
        );
        assert_eq!(
            rasn::jer::decode::<RelativeOid>(&rasn::jer::encode(&value).unwrap()).unwrap(),
            value
        );
    }
    assert_eq!(
        rasn::oer::encode(&RelativeOid::new(vec![40]).unwrap()).unwrap(),
        [1, 40]
    );
    assert!(RelativeOid::new(vec![]).is_none());
    let empty = RelativeOid::new_unchecked(vec![].into());
    assert!(rasn::jer::encode(&empty).is_err());
    assert!(rasn::coer::encode(&empty).is_err());
    for text in [
        r#""""#,
        r#""1.""#,
        r#"".1""#,
        r#""+1""#,
        r#""01""#,
        r#""1.-2""#,
        r#""4294967296""#,
        "[]",
        r#""bad--name(1)""#,
    ] {
        assert!(rasn::jer::decode::<RelativeOid>(text).is_err(), "{text}");
    }
    for contents in [
        &[][..],
        &[0x80, 0],
        &[0x81],
        &[0x90, 0x80, 0x80, 0x80, 0x00],
    ] {
        let mut oer = vec![contents.len() as u8];
        oer.extend_from_slice(contents);
        assert!(
            rasn::coer::decode::<RelativeOid>(&oer).is_err(),
            "{contents:?}"
        );
        let mut ber = vec![0x0d, contents.len() as u8];
        ber.extend_from_slice(contents);
        assert!(
            rasn::ber::decode::<RelativeOid>(&ber).is_err(),
            "{contents:?}"
        );
    }
}

#[test]
fn relative_oid_in_constructed_values() {
    #[derive(AsnType, Decode, Encode, Debug, PartialEq)]
    #[rasn(automatic_tags)]
    struct Address {
        selected: bool,
        path: RelativeOid,
        anchor: Option<RelativeOid>,
    }
    let value = Address {
        selected: true,
        path: RelativeOid::new(vec![8571, 3, 2]).unwrap(),
        anchor: Some(RelativeOid::new(vec![99, 128]).unwrap()),
    };
    macro_rules! roundtrip {
        ($codec:ident) => {
            assert_eq!(
                rasn::$codec::decode::<Address>(&rasn::$codec::encode(&value).unwrap()).unwrap(),
                value
            );
        };
    }
    roundtrip!(ber);
    roundtrip!(aper);
    roundtrip!(uper);
    roundtrip!(jer);
    roundtrip!(xer);
    roundtrip!(avn);
    roundtrip!(coer);
}
