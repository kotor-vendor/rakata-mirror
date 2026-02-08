/// Known KotOR resource types used for extension mapping and dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceType {
    /// Unknown or unsupported type.
    Invalid,
    /// Generic GFF container.
    Gff,
    /// Area (`.are`) GFF generic.
    Are,
    /// Dialogue (`.dlg`) GFF generic.
    Dlg,
    /// Module instance (`.git`) GFF generic.
    Git,
    /// Module info (`.ifo`) GFF generic.
    Ifo,
    /// Journal (`.jrl`) GFF generic.
    Jrl,
    /// Pathing (`.pth`) GFF generic.
    Pth,
    /// Creature (`.utc`) GFF generic.
    Utc,
    /// Door (`.utd`) GFF generic.
    Utd,
    /// Encounter (`.ute`) GFF generic.
    Ute,
    /// Item (`.uti`) GFF generic.
    Uti,
    /// Merchant (`.utm`) GFF generic.
    Utm,
    /// Placeable (`.utp`) GFF generic.
    Utp,
    /// Sound (`.uts`) GFF generic.
    Uts,
    /// Trigger (`.utt`) GFF generic.
    Utt,
    /// Waypoint (`.utw`) GFF generic.
    Utw,
    /// 2DA table.
    TwoDa,
    /// TLK talk table.
    Tlk,
    /// ERF archive.
    Erf,
    /// MOD archive.
    Mod,
    /// SAV archive.
    Sav,
    /// RIM archive.
    Rim,
    /// BIF archive.
    Bif,
    /// BZF archive variant.
    Bzf,
    /// KEY index.
    Key,
    /// LIP file.
    Lip,
    /// SSF file.
    Ssf,
    /// LYT file.
    Lyt,
    /// VIS file.
    Vis,
    /// LTR file.
    Ltr,
    /// TXI sidecar text.
    Txi,
    /// TPC texture.
    Tpc,
    /// TGA texture.
    Tga,
    /// DDS texture.
    Dds,
    /// WAV (including KotOR-obfuscated variants).
    Wav,
    /// BWM walkmesh.
    Bwm,
    /// WOK walkmesh extension.
    Wok,
    /// MDL model.
    Mdl,
    /// NCS compiled script.
    Ncs,
}

impl ResourceType {
    /// Returns the canonical lowercase extension (without dot).
    pub fn extension(self) -> &'static str {
        match self {
            Self::Invalid => "",
            Self::Gff => "gff",
            Self::Are => "are",
            Self::Dlg => "dlg",
            Self::Git => "git",
            Self::Ifo => "ifo",
            Self::Jrl => "jrl",
            Self::Pth => "pth",
            Self::Utc => "utc",
            Self::Utd => "utd",
            Self::Ute => "ute",
            Self::Uti => "uti",
            Self::Utm => "utm",
            Self::Utp => "utp",
            Self::Uts => "uts",
            Self::Utt => "utt",
            Self::Utw => "utw",
            Self::TwoDa => "2da",
            Self::Tlk => "tlk",
            Self::Erf => "erf",
            Self::Mod => "mod",
            Self::Sav => "sav",
            Self::Rim => "rim",
            Self::Bif => "bif",
            Self::Bzf => "bzf",
            Self::Key => "key",
            Self::Lip => "lip",
            Self::Ssf => "ssf",
            Self::Lyt => "lyt",
            Self::Vis => "vis",
            Self::Ltr => "ltr",
            Self::Txi => "txi",
            Self::Tpc => "tpc",
            Self::Tga => "tga",
            Self::Dds => "dds",
            Self::Wav => "wav",
            Self::Bwm => "bwm",
            Self::Wok => "wok",
            Self::Mdl => "mdl",
            Self::Ncs => "ncs",
        }
    }

    /// Maps a file extension to [`ResourceType`].
    ///
    /// The input can include or omit the leading dot and is matched
    /// case-insensitively.
    pub fn from_extension(ext: &str) -> Self {
        let normalized = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        match normalized.as_str() {
            "gff" => Self::Gff,
            "are" => Self::Are,
            "dlg" => Self::Dlg,
            "git" => Self::Git,
            "ifo" => Self::Ifo,
            "jrl" => Self::Jrl,
            "pth" => Self::Pth,
            "utc" => Self::Utc,
            "utd" => Self::Utd,
            "ute" => Self::Ute,
            "uti" => Self::Uti,
            "utm" => Self::Utm,
            "utp" => Self::Utp,
            "uts" => Self::Uts,
            "utt" => Self::Utt,
            "utw" => Self::Utw,
            "2da" => Self::TwoDa,
            "tlk" => Self::Tlk,
            "erf" => Self::Erf,
            "mod" => Self::Mod,
            "sav" => Self::Sav,
            "rim" => Self::Rim,
            "bif" => Self::Bif,
            "bzf" => Self::Bzf,
            "key" => Self::Key,
            "lip" => Self::Lip,
            "ssf" => Self::Ssf,
            "lyt" => Self::Lyt,
            "vis" => Self::Vis,
            "ltr" => Self::Ltr,
            "txi" => Self::Txi,
            "tpc" => Self::Tpc,
            "tga" => Self::Tga,
            "dds" => Self::Dds,
            "wav" => Self::Wav,
            "bwm" => Self::Bwm,
            "wok" => Self::Wok,
            "mdl" => Self::Mdl,
            "ncs" => Self::Ncs,
            _ => Self::Invalid,
        }
    }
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
}
