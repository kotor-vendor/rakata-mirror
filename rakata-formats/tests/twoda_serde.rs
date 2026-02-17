#[cfg(feature = "serde")]
mod tests {
    use rakata_formats::twoda::{
        read_twoda_auto, read_twoda_from_csv_bytes, read_twoda_from_json,
        read_twoda_from_json_bytes, write_twoda_to_csv_vec, write_twoda_to_json,
        write_twoda_to_json_vec, TwoDa,
    };
    use std::io::Cursor;

    fn make_test_twoda() -> TwoDa {
        let mut table = TwoDa::new(vec!["col1".into(), "col2".into()]);
        table
            .push_row("row1", vec!["val1".into(), "val2".into()])
            .expect("valid row");
        table
            .push_row("row2", vec!["val3".into(), "val4".into()])
            .expect("valid row");
        table
    }

    #[test]
    fn roundtrip_csv() {
        let table = make_test_twoda();
        let bytes = write_twoda_to_csv_vec(&table).expect("write csv");
        let text = String::from_utf8(bytes.clone()).expect("utf8");

        println!("CSV Output:\n{}", text);
        assert!(text.contains("label,col1,col2"));
        assert!(text.contains("row1,val1,val2"));

        let parsed = read_twoda_from_csv_bytes(&bytes).expect("read csv");
        assert_eq!(table, parsed);
    }

    #[test]
    fn roundtrip_json() {
        let table = make_test_twoda();
        let json = write_twoda_to_json(&table).expect("write json");

        println!("JSON Output:\n{}", json);
        assert!(json.contains("\"headers\":"));
        assert!(json.contains("\"col1\""));

        let parsed = read_twoda_from_json(&json).expect("read json");
        assert_eq!(table, parsed);

        let bytes = write_twoda_to_json_vec(&table).expect("write json vec");
        let parsed_vec = read_twoda_from_json_bytes(&bytes).expect("read json bytes");
        assert_eq!(table, parsed_vec);
    }

    #[test]
    fn read_auto_detects_csv() {
        let table = make_test_twoda();
        let bytes = write_twoda_to_csv_vec(&table).expect("write csv");
        let mut cursor = Cursor::new(bytes);

        let parsed = read_twoda_auto(&mut cursor, "file.csv").expect("auto read csv");
        assert_eq!(table, parsed);
    }

    #[test]
    fn read_auto_detects_json() {
        let table = make_test_twoda();
        let bytes = write_twoda_to_json_vec(&table).expect("write json");
        let mut cursor = Cursor::new(bytes);

        let parsed = read_twoda_auto(&mut cursor, "file.json").expect("auto read json");
        assert_eq!(table, parsed);
    }
}
