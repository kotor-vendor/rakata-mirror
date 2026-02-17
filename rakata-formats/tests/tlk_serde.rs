#[cfg(feature = "serde")]
mod tests {
    use rakata_core::{LanguageId, ResRef};
    use rakata_formats::tlk::{
        read_tlk_from_json, read_tlk_from_json_bytes, write_tlk_to_json, write_tlk_to_json_vec,
        Tlk, TlkEntry,
    };

    fn make_test_tlk() -> Tlk {
        let mut tlk = Tlk::new(0);
        tlk.entries.push(TlkEntry::new(
            "Hello, world!",
            ResRef::new("n_test").unwrap(),
        ));
        let mut second = TlkEntry::new("Second entry", ResRef::blank());
        second.sound_length = 3.5;
        second.sound_length_present = true;
        tlk.entries.push(second);
        tlk
    }

    #[test]
    fn roundtrip_json() {
        let tlk = make_test_tlk();
        let json = write_tlk_to_json(&tlk).expect("write json");

        println!("JSON Output:\n{}", json);
        assert!(json.contains("\"text\": \"Hello, world!\""));
        assert!(json.contains("\"voiceover\": \"n_test\""));
        assert!(json.contains("\"sound_length\": 3.5"));

        let parsed = read_tlk_from_json(&json).expect("read json");
        assert_eq!(tlk, parsed);

        let bytes = write_tlk_to_json_vec(&tlk).expect("write json vec");
        let parsed_vec = read_tlk_from_json_bytes(&bytes).expect("read json bytes");
        assert_eq!(tlk, parsed_vec);
    }
}
