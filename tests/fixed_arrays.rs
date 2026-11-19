use rasn::{Codec, prelude::*};

#[derive(AsnType, Debug, Decode, Encode, PartialEq)]
#[rasn(delegate, identifier = "Flags")]
struct ArrayFlags([bool; 3]);

#[derive(AsnType, Debug, Decode, Encode, PartialEq)]
#[rasn(delegate, identifier = "Flags", size("3"))]
struct VectorFlags(SequenceOf<bool>);

#[derive(AsnType, Debug, Decode, Encode, PartialEq)]
struct TaggedFlags {
    #[rasn(tag(2))]
    flags: Option<[bool; 3]>,
}

#[test]
fn fixed_arrays_match_constrained_vectors() {
    let array = ArrayFlags([true, false, true]);
    let vector = VectorFlags(array.0.to_vec());
    for codec in [
        Codec::Ber,
        Codec::Cer,
        Codec::Der,
        Codec::Aper,
        Codec::Uper,
        Codec::Oer,
        Codec::Coer,
    ] {
        let encoded = codec.encode_to_binary(&array).unwrap();
        assert_eq!(encoded, codec.encode_to_binary(&vector).unwrap(), "{codec:?}");
        assert_eq!(codec.decode_from_binary::<ArrayFlags>(&encoded).unwrap(), array);
        assert_eq!(codec.decode_from_binary::<VectorFlags>(&encoded).unwrap(), vector);
        match codec {
            Codec::Aper | Codec::Uper => assert_eq!(encoded, [0xa0]),
            Codec::Oer | Codec::Coer => assert_eq!(encoded, [0x01, 0x03, 0xff, 0, 0xff]),
            _ => {}
        }
    }

    let jer = rasn::jer::encode(&array).unwrap();
    assert_eq!(jer, rasn::jer::encode(&vector).unwrap());
    assert_eq!(rasn::jer::decode::<ArrayFlags>(&jer).unwrap(), array);
    assert_eq!(rasn::jer::decode::<VectorFlags>(&jer).unwrap(), vector);

    let xer = rasn::xer::encode(&array).unwrap();
    assert_eq!(xer, rasn::xer::encode(&vector).unwrap());
    assert_eq!(rasn::xer::decode::<ArrayFlags>(&xer).unwrap(), array);
    assert_eq!(rasn::xer::decode::<VectorFlags>(&xer).unwrap(), vector);

    let integers = [Integer::from(1), Integer::from(2), Integer::from(3)];
    let avn = rasn::avn::encode(&integers).unwrap();
    assert_eq!(avn, rasn::avn::encode(&integers.to_vec()).unwrap());
    assert_eq!(rasn::avn::decode::<[Integer; 3]>(&avn).unwrap(), integers);
    assert_eq!(rasn::avn::decode::<SequenceOf<Integer>>(&avn).unwrap(), integers);
}

#[test]
fn fixed_arrays_reject_wrong_counts() {
    for value in [vec![true; 2], vec![true; 4]] {
        for codec in [Codec::Ber, Codec::Der, Codec::Coer] {
            let encoded = codec.encode_to_binary(&value).unwrap();
            assert!(codec.decode_from_binary::<[bool; 3]>(&encoded).is_err(), "{codec:?}");
        }
        let encoded = rasn::jer::encode(&value).unwrap();
        assert!(rasn::jer::decode::<[bool; 3]>(&encoded).is_err());
    }
}

#[test]
fn tagged_optional_arrays_and_non_copy_elements_round_trip() {
    for flags in [None, Some([true, false, true])] {
        let value = TaggedFlags { flags };
        for codec in [Codec::Der, Codec::Aper, Codec::Uper, Codec::Coer] {
            let encoded = codec.encode_to_binary(&value).unwrap();
            assert_eq!(codec.decode_from_binary::<TaggedFlags>(&encoded).unwrap(), value);
        }
        let encoded = rasn::jer::encode(&value).unwrap();
        assert_eq!(rasn::jer::decode::<TaggedFlags>(&encoded).unwrap(), value);
    }

    let strings: [Utf8String; 3] = ["one".into(), "two".into(), "three".into()];
    let der = rasn::der::encode(&strings).unwrap();
    assert_eq!(der, rasn::der::encode(&strings.to_vec()).unwrap());
    assert_eq!(rasn::der::decode::<[Utf8String; 3]>(&der).unwrap(), strings);
}

#[derive(AsnType, Debug, Decode, Encode, PartialEq)]
struct PerRecord<T> {
    values: T,
    #[rasn(value("0..7"))]
    trailing: u8,
}

#[test]
fn fixed_per_arrays_preserve_the_trailing_field() {
    macro_rules! check_size {
        ($count:literal, $size:literal) => {{
            #[derive(AsnType, Debug, Decode, Encode, PartialEq)]
            #[rasn(delegate, size($size))]
            struct FixedVector(SequenceOf<bool>);

            let mut values = [false; $count];
            if let Some(last) = values.last_mut() {
                *last = true;
            }
            let vector = PerRecord {
                values: FixedVector(values.to_vec()),
                trailing: 5,
            };
            let array = PerRecord { values, trailing: 5 };
            for codec in [Codec::Aper, Codec::Uper] {
                let encoded = codec.encode_to_binary(&vector).unwrap();
                assert_eq!(
                    encoded,
                    codec.encode_to_binary(&array).unwrap(),
                    "{codec:?} size {}",
                    $count
                );
                assert_eq!(
                    codec.decode_from_binary::<PerRecord<[bool; $count]>>(&encoded).unwrap(),
                    array
                );
                assert_eq!(
                    codec.decode_from_binary::<PerRecord<FixedVector>>(&encoded).unwrap(),
                    vector
                );
            }
        }};
    }
    check_size!(0, "0");
    check_size!(1, "1");
    check_size!(65_535, "65535");
    check_size!(65_536, "65536");
}
