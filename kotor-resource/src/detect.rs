use crate::ResourceType;

/// KotOR SFX-obfuscated WAV magic marker.
const SFX_WAV_MAGIC: [u8; 4] = [0xFF, 0xF3, 0x60, 0xC4];

/// Detects a resource type from binary signature and optional extension hint.
///
/// Detection priority:
/// 1. Strong 8-byte signatures (`LTR V1.0`, `BWM V1.0`)
/// 2. KotOR WAV obfuscation marker
/// 3. 4-byte magic values
/// 4. Extension hint fallback
pub fn detect_resource_type(bytes: &[u8], extension_hint: Option<&str>) -> ResourceType {
    if bytes.len() >= 8 {
        if &bytes[..8] == b"LTR V1.0" {
            return ResourceType::Ltr;
        }
        if &bytes[..4] == b"BWM " && &bytes[4..8] == b"V1.0" {
            return ResourceType::Bwm;
        }
    }

    if bytes.starts_with(&SFX_WAV_MAGIC) {
        return ResourceType::Wav;
    }

    if bytes.len() >= 4 {
        let first4 = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if let Some(resource_type) = detect_by_first4(first4) {
            return resource_type;
        }
    }

    extension_hint
        .map(ResourceType::from_extension)
        .unwrap_or(ResourceType::Invalid)
}

/// Maps a four-byte magic header to a known resource type.
fn detect_by_first4(first4: [u8; 4]) -> Option<ResourceType> {
    let detected = match &first4 {
        b"2DA " => ResourceType::TwoDa,
        b"TLK " => ResourceType::Tlk,
        b"ERF " => ResourceType::Erf,
        b"MOD " => ResourceType::Mod,
        b"SAV " => ResourceType::Sav,
        b"RIM " => ResourceType::Rim,
        b"BIF " => ResourceType::Bif,
        b"BZF " => ResourceType::Bzf,
        b"KEY " => ResourceType::Key,
        b"LIP " => ResourceType::Lip,
        b"SSF " => ResourceType::Ssf,
        b"NCS " => ResourceType::Ncs,
        b"DDS " => ResourceType::Dds,
        b"RIFF" => ResourceType::Wav,
        b"GFF " => ResourceType::Gff,
        b"ARE " => ResourceType::Are,
        b"DLG " => ResourceType::Dlg,
        b"GIT " => ResourceType::Git,
        b"IFO " => ResourceType::Ifo,
        b"JRL " => ResourceType::Jrl,
        b"PTH " => ResourceType::Pth,
        b"UTC " => ResourceType::Utc,
        b"UTD " => ResourceType::Utd,
        b"UTE " => ResourceType::Ute,
        b"UTI " => ResourceType::Uti,
        b"UTM " => ResourceType::Utm,
        b"UTP " => ResourceType::Utp,
        b"UTS " => ResourceType::Uts,
        b"UTT " => ResourceType::Utt,
        b"UTW " => ResourceType::Utw,
        _ => return None,
    };
    Some(detected)
}

#[cfg(test)]
mod tests {
    use super::detect_resource_type;
    use crate::ResourceType;

    #[test]
    fn detects_core_magic_headers() {
        assert_eq!(detect_resource_type(b"2DA V2.b", None), ResourceType::TwoDa);
        assert_eq!(detect_resource_type(b"TLK V3.0", None), ResourceType::Tlk);
        assert_eq!(detect_resource_type(b"RIM V1.0", None), ResourceType::Rim);
        assert_eq!(detect_resource_type(b"KEY V1  ", None), ResourceType::Key);
    }

    #[test]
    fn detects_erf_related_types() {
        assert_eq!(detect_resource_type(b"ERF V1.0", None), ResourceType::Erf);
        assert_eq!(detect_resource_type(b"MOD V1.0", None), ResourceType::Mod);
        assert_eq!(detect_resource_type(b"SAV V1.0", None), ResourceType::Sav);
    }

    #[test]
    fn detects_gff_generics_by_magic() {
        assert_eq!(detect_resource_type(b"UTC \0\0", None), ResourceType::Utc);
        assert_eq!(detect_resource_type(b"UTI \0\0", None), ResourceType::Uti);
        assert_eq!(detect_resource_type(b"ARE \0\0", None), ResourceType::Are);
    }

    #[test]
    fn detects_wav_special_magic() {
        assert_eq!(
            detect_resource_type(&[0xFF, 0xF3, 0x60, 0xC4, 0, 0, 0, 0], None),
            ResourceType::Wav
        );
        assert_eq!(detect_resource_type(b"RIFFxxxx", None), ResourceType::Wav);
    }

    #[test]
    fn uses_extension_fallback_for_text_formats() {
        assert_eq!(
            detect_resource_type(b"random", Some("txi")),
            ResourceType::Txi
        );
        assert_eq!(
            detect_resource_type(b"random", Some(".vis")),
            ResourceType::Vis
        );
        assert_eq!(
            detect_resource_type(b"random", Some("lyt")),
            ResourceType::Lyt
        );
    }
}
