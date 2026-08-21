#[cfg(feature = "serde")]
mod tests {
    use rakata_core::StrRef;
    use rakata_formats::gff::{
        read_gff_from_json, write_gff_to_json, Gff, GffLocalizedString, GffLocalizedSubstring,
        GffStruct, GffValue,
    };
    use rakata_formats::gff_label;

    fn make_complex_gff() -> Gff {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("uint8"), GffValue::UInt8(255));
        root.push_field(gff_label!("int8"), GffValue::Int8(-127));
        root.push_field(gff_label!("uint16"), GffValue::UInt16(65535));
        root.push_field(gff_label!("int16"), GffValue::Int16(-32768));
        root.push_field(gff_label!("uint32"), GffValue::UInt32(u32::MAX));
        root.push_field(gff_label!("int32"), GffValue::Int32(i32::MIN));
        root.push_field(gff_label!("uint64"), GffValue::UInt64(4_294_967_296));
        root.push_field(gff_label!("int64"), GffValue::Int64(2_147_483_647));
        root.push_field(gff_label!("single"), GffValue::Single(12.345));
        root.push_field(gff_label!("double"), GffValue::Double(12.345678901234));
        root.push_field(gff_label!("string"), GffValue::String("test_string".into()));
        root.push_field(gff_label!("resref"), GffValue::resref_lit("test_resref"));
        root.push_field(
            gff_label!("locstring"),
            GffValue::LocalizedString(GffLocalizedString {
                string_ref: StrRef::from(12345),
                substrings: vec![GffLocalizedSubstring {
                    string_id: 0, // English, Masculine
                    text: "Hello".into(),
                }],
            }),
        );
        root.push_field(
            gff_label!("binary"),
            GffValue::Binary(vec![0xDE, 0xAD, 0xBE, 0xEF]),
        );
        root.push_field(gff_label!("vector3"), GffValue::Vector3([1.0, 2.0, 3.0]));
        root.push_field(
            gff_label!("vector4"),
            GffValue::Vector4([1.0, 2.0, 3.0, 4.0]),
        );

        // Nested struct
        let mut nested = GffStruct::new(100);
        nested.push_field(gff_label!("nested_int"), GffValue::Int32(42));
        root.push_field(gff_label!("struct"), GffValue::Struct(Box::new(nested)));

        // List
        let mut list_item1 = GffStruct::new(200);
        list_item1.push_field(gff_label!("item_val"), GffValue::Int32(1));
        let mut list_item2 = GffStruct::new(200);
        list_item2.push_field(gff_label!("item_val"), GffValue::Int32(2));
        root.push_field(
            gff_label!("list"),
            GffValue::List(vec![list_item1, list_item2]),
        );

        Gff::new(*b"TEST", root)
    }

    /// A vanilla `.dlg` node carries `SoundExists` six times, and keying the
    /// DTO's fields by label dropped five of them without failing. The
    /// substrings go in alongside because they used to be keyed too.
    #[test]
    fn a_repeated_label_survives_the_json_round_trip() {
        let mut root = GffStruct::new(-1);
        for value in 0..6u8 {
            root.push_field(gff_label!("SoundExists"), GffValue::UInt8(value));
        }
        root.push_field(
            gff_label!("Text"),
            GffValue::LocalizedString(GffLocalizedString {
                string_ref: StrRef::from(7),
                substrings: vec![
                    GffLocalizedSubstring {
                        string_id: 1,
                        text: "feminine".into(),
                    },
                    GffLocalizedSubstring {
                        string_id: 0,
                        text: "masculine".into(),
                    },
                ],
            }),
        );
        let original = Gff::new(*b"DLG ", root);

        let json = write_gff_to_json(&original).expect("write json");
        let back = read_gff_from_json(&json).expect("read json");

        assert_eq!(back, original, "the JSON round trip lost or reordered data");
    }

    #[test]
    fn roundtrip_json() {
        let original = make_complex_gff();
        let json = write_gff_to_json(&original).expect("write json");

        println!("GFF JSON:\n{}", json);

        // Verify JSON structure (checking key presence mainly)
        assert!(json.contains(r#""file_type": "TEST""#));
        assert!(json.contains(r#""type": "UInt8""#));
        assert!(json.contains(r#""type": "Vector3""#));
        // Verify hex binary encoding
        assert!(json.contains(r#""value": "DEADBEEF""#));

        let parsed = read_gff_from_json(&json).expect("read json");

        // Note: Field order in original root might be different from parsed root
        // because we used BTreeMap for fields in serialization.

        assert_eq!(original.file_type, parsed.file_type);
        assert_eq!(original.root.struct_id, parsed.root.struct_id);

        for field in &original.root.fields {
            let parsed_val = parsed
                .root
                .field(field.label.as_str())
                .expect("field missing in parsed");
            // Vector3 float comparison might be tricky if not bit-exact, but GffValue derives PartialEq
            // which usually does bitwise equality for floats or strict equality.
            // Since we just roundtripped via text, precision might drift slightly if not careful,
            // but standard JSON float parsing usually handles roundtrip well for standard values.
            assert_eq!(&field.value, parsed_val, "Field mismatch: {}", field.label);
        }
    }
}
