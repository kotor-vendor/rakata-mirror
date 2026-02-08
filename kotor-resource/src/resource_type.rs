macro_rules! define_resource_types {
    ($( $(#[$meta:meta])* $variant:ident => $ext:literal, )+ ) => {
        /// Known KotOR resource types used for extension mapping and dispatch.
        ///
        /// The variant-to-extension mapping is defined from one source table to
        /// avoid drift between conversion methods.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum ResourceType {
            $(
                $(#[$meta])*
                $variant,
            )+
        }

        impl ResourceType {
            /// Ordered list of all supported resource types.
            pub const ALL: &'static [Self] = &[
                $(Self::$variant,)+
            ];

            /// Returns the canonical lowercase extension (without dot).
            pub fn extension(self) -> &'static str {
                match self {
                    $(Self::$variant => $ext,)+
                }
            }

            /// Maps a file extension to [`ResourceType`].
            ///
            /// The input can include or omit the leading dot and is matched
            /// case-insensitively.
            pub fn from_extension(ext: &str) -> Self {
                let normalized = ext.trim().trim_start_matches('.').to_ascii_lowercase();
                match normalized.as_str() {
                    $($ext => Self::$variant,)+
                    _ => Self::Invalid,
                }
            }
        }
    };
}

define_resource_types! {
    /// Unknown or unsupported type.
    Invalid => "",
    /// Generic GFF container.
    Gff => "gff",
    /// Area (`.are`) GFF generic.
    Are => "are",
    /// Dialogue (`.dlg`) GFF generic.
    Dlg => "dlg",
    /// Module instance (`.git`) GFF generic.
    Git => "git",
    /// Module info (`.ifo`) GFF generic.
    Ifo => "ifo",
    /// Journal (`.jrl`) GFF generic.
    Jrl => "jrl",
    /// Pathing (`.pth`) GFF generic.
    Pth => "pth",
    /// Creature (`.utc`) GFF generic.
    Utc => "utc",
    /// Door (`.utd`) GFF generic.
    Utd => "utd",
    /// Encounter (`.ute`) GFF generic.
    Ute => "ute",
    /// Item (`.uti`) GFF generic.
    Uti => "uti",
    /// Merchant (`.utm`) GFF generic.
    Utm => "utm",
    /// Placeable (`.utp`) GFF generic.
    Utp => "utp",
    /// Sound (`.uts`) GFF generic.
    Uts => "uts",
    /// Trigger (`.utt`) GFF generic.
    Utt => "utt",
    /// Waypoint (`.utw`) GFF generic.
    Utw => "utw",
    /// 2DA table.
    TwoDa => "2da",
    /// TLK talk table.
    Tlk => "tlk",
    /// ERF archive.
    Erf => "erf",
    /// MOD archive.
    Mod => "mod",
    /// SAV archive.
    Sav => "sav",
    /// RIM archive.
    Rim => "rim",
    /// BIF archive.
    Bif => "bif",
    /// BZF archive variant.
    Bzf => "bzf",
    /// KEY index.
    Key => "key",
    /// LIP file.
    Lip => "lip",
    /// SSF file.
    Ssf => "ssf",
    /// LYT file.
    Lyt => "lyt",
    /// VIS file.
    Vis => "vis",
    /// LTR file.
    Ltr => "ltr",
    /// TXI sidecar text.
    Txi => "txi",
    /// TPC texture.
    Tpc => "tpc",
    /// TGA texture.
    Tga => "tga",
    /// DDS texture.
    Dds => "dds",
    /// WAV (including KotOR-obfuscated variants).
    Wav => "wav",
    /// BWM walkmesh.
    Bwm => "bwm",
    /// WOK walkmesh extension.
    Wok => "wok",
    /// MDL model.
    Mdl => "mdl",
    /// NCS compiled script.
    Ncs => "ncs",
}

#[cfg(test)]
mod tests {
    use super::ResourceType;

    #[test]
    fn extension_round_trip() {
        let rt = ResourceType::from_extension(".rim");
        assert_eq!(rt, ResourceType::Rim);
        assert_eq!(rt.extension(), "rim");
    }

    #[test]
    fn invalid_extension_maps_to_invalid() {
        assert_eq!(ResourceType::from_extension("foo"), ResourceType::Invalid);
    }

    #[test]
    fn all_extensions_roundtrip() {
        for resource_type in ResourceType::ALL {
            if *resource_type == ResourceType::Invalid {
                continue;
            }
            let ext = resource_type.extension();
            assert_eq!(ResourceType::from_extension(ext), *resource_type);
        }
    }
}
