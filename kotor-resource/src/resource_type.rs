#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceType {
    Invalid,
    Gff,
    Are,
    Dlg,
    Git,
    Ifo,
    Jrl,
    Pth,
    Utc,
    Utd,
    Ute,
    Uti,
    Utm,
    Utp,
    Uts,
    Utt,
    Utw,
    TwoDa,
    Tlk,
    Erf,
    Mod,
    Sav,
    Rim,
    Bif,
    Bzf,
    Key,
    Lip,
    Ssf,
    Lyt,
    Vis,
    Ltr,
    Txi,
    Tpc,
    Tga,
    Dds,
    Wav,
    Bwm,
    Wok,
    Mdl,
    Ncs,
}

impl ResourceType {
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
