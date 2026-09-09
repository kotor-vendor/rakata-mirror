use num_enum::{IntoPrimitive, TryFromPrimitive};

macro_rules! define_resource_types {
    ($( $(#[$meta:meta])* $variant:ident => { ext: $ext:literal, type_id: $type_id:literal }, )+ ) => {
        /// Known KotOR resource types used for extension mapping and dispatch.
        ///
        /// The variant-to-extension and variant-to-type-id mappings are defined
        /// from one source table to avoid drift between conversion methods.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, IntoPrimitive, TryFromPrimitive)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        #[repr(u16)]
        pub enum ResourceType {
            $(
                $(#[$meta])*
                $variant = $type_id,
            )+
        }

        impl ResourceType {
            /// Ordered list of all supported resource types.
            pub const ALL: &'static [Self] = &[
                $(Self::$variant,)+
            ];

            /// The resource types the engine stores as GFF trees.
            ///
            /// Declared here rather than inferred, because nothing about a
            /// type id or an extension says a file is a GFF: the only signal
            /// is the four-byte magic, and `2DA ` and `ERF ` sit in the same
            /// magic table without being GFFs. [`detect`](crate::detect)
            /// builds its GFF arms from this list, so the two cannot drift.
            ///
            /// `Gff` is the generic container with no type of its own, which
            /// a `.res` sidecar and a `.bic` both present as. The other
            /// seventeen each have a page under `docs/src/formats/gff/`, and
            /// that is the population this was checked against: building it
            /// from the detector's magic table instead would have inherited
            /// that table's own gap, which is how `Gui` was missed first time.
            pub const GFF_BACKED: &'static [Self] = &[
                Self::Gff,
                Self::Are,
                Self::Dlg,
                Self::Fac,
                Self::Git,
                Self::Gui,
                Self::Ifo,
                Self::Jrl,
                Self::Pth,
                Self::Utc,
                Self::Utd,
                Self::Ute,
                Self::Uti,
                Self::Utm,
                Self::Utp,
                Self::Uts,
                Self::Utt,
                Self::Utw,
            ];

            /// The four-byte magic a GFF of this type opens with, or `None`
            /// for a type that is not stored as a GFF.
            ///
            /// The extension uppercased and padded, which holds for every
            /// member of [`Self::GFF_BACKED`].
            #[must_use]
            pub fn gff_magic(self) -> Option<[u8; 4]> {
                if !Self::GFF_BACKED.contains(&self) {
                    return None;
                }
                let ext = self.extension().as_bytes();
                let mut magic = [b' '; 4];
                magic[..ext.len()].copy_from_slice(ext);
                magic.make_ascii_uppercase();
                Some(magic)
            }

            /// Returns the canonical lowercase extension (without dot).
            pub fn extension(self) -> &'static str {
                match self {
                    $(Self::$variant => $ext,)+
                }
            }

            /// Returns the canonical numeric resource type ID used in container
            /// index tables.
            ///
            /// `Invalid` uses the sentinel `0xFFFF` in this API.
            pub const fn type_id(self) -> u16 {
                // CAST SAFETY: #[repr(u16)] guarantees this is a lossless
                // bit-preserving conversion. Cannot use .into() in const fn.
                #[allow(clippy::as_conversions)]
                { self as u16 }
            }

            /// Maps a numeric resource type ID to a known [`ResourceType`].
            ///
            /// Unknown IDs return `None` so callers can preserve them losslessly.
            ///
            /// So does anything at or above [`NOT_AN_ENGINE_ID`]. Those name
            /// types this crate has to talk about that the engine never files
            /// in a container, so no number read out of one can mean them.
            pub const fn from_type_id(type_id: u16) -> Option<Self> {
                if type_id >= NOT_AN_ENGINE_ID {
                    return None;
                }
                match type_id {
                    $($type_id => Some(Self::$variant),)+
                    _ => None,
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

/// Type ids at or above this are this API's own rather than the engine's.
///
/// The engine's highest is `26000` for `bzf`, and every id below this line
/// appears in a container's index table. The ones above name types this crate
/// still has to talk about, which the engine keeps outside the resource system
/// entirely, so [`ResourceType::from_type_id`] refuses them: no number read out
/// of an archive can mean one.
///
/// Writing one into a container would put a type id in a file that no engine
/// assigns. Nothing does, because nothing files these in a container, which is
/// the property that put them up here.
pub const NOT_AN_ENGINE_ID: u16 = 0xFF00;

define_resource_types! {
    /// Unknown or unsupported type.
    Invalid => { ext: "", type_id: 65535 },
    /// Bink video (`.bik`), which the engine keeps outside the resource system.
    ///
    /// Movies are found by walking the `movies` directory by name rather than
    /// by resref and type, so the engine assigns no id and the one here is this
    /// API's own. Named anyway because a tool sorting a mod's payload has to
    /// tell a movie from an override resource, and an extension it cannot name
    /// is one it has to special-case in text.
    Bik => { ext: "bik", type_id: 65281 },
    /// Generic GFF container.
    Gff => { ext: "gff", type_id: 2037 },
    /// Area (`.are`) GFF generic.
    Are => { ext: "are", type_id: 2012 },
    /// Dialogue (`.dlg`) GFF generic.
    Dlg => { ext: "dlg", type_id: 2029 },
    /// Faction table (`.fac`) GFF generic.
    Fac => { ext: "fac", type_id: 2038 },
    /// Module instance (`.git`) GFF generic.
    Git => { ext: "git", type_id: 2023 },
    /// Module info (`.ifo`) GFF generic.
    Ifo => { ext: "ifo", type_id: 2014 },
    /// Journal (`.jrl`) GFF generic.
    Jrl => { ext: "jrl", type_id: 2056 },
    /// Pathing (`.pth`) GFF generic.
    Pth => { ext: "pth", type_id: 3003 },
    /// Creature (`.utc`) GFF generic.
    Utc => { ext: "utc", type_id: 2027 },
    /// Door (`.utd`) GFF generic.
    Utd => { ext: "utd", type_id: 2042 },
    /// Encounter (`.ute`) GFF generic.
    Ute => { ext: "ute", type_id: 2040 },
    /// Item (`.uti`) GFF generic.
    Uti => { ext: "uti", type_id: 2025 },
    /// Merchant (`.utm`) GFF generic.
    Utm => { ext: "utm", type_id: 2051 },
    /// Placeable (`.utp`) GFF generic.
    Utp => { ext: "utp", type_id: 2044 },
    /// Sound (`.uts`) GFF generic.
    Uts => { ext: "uts", type_id: 2035 },
    /// Trigger (`.utt`) GFF generic.
    Utt => { ext: "utt", type_id: 2032 },
    /// Waypoint (`.utw`) GFF generic.
    Utw => { ext: "utw", type_id: 2058 },
    /// 2DA table.
    TwoDa => { ext: "2da", type_id: 2017 },
    /// TLK talk table.
    Tlk => { ext: "tlk", type_id: 2018 },
    /// ERF archive.
    Erf => { ext: "erf", type_id: 9997 },
    /// MOD archive.
    Mod => { ext: "mod", type_id: 2011 },
    /// SAV archive.
    Sav => { ext: "sav", type_id: 2057 },
    /// RIM archive.
    Rim => { ext: "rim", type_id: 3002 },
    /// BIF archive.
    Bif => { ext: "bif", type_id: 9998 },
    /// BZF archive variant.
    Bzf => { ext: "bzf", type_id: 26000 },
    /// KEY index.
    Key => { ext: "key", type_id: 9999 },
    /// LIP file.
    Lip => { ext: "lip", type_id: 3004 },
    /// SSF file.
    Ssf => { ext: "ssf", type_id: 2060 },
    /// LYT file.
    Lyt => { ext: "lyt", type_id: 3000 },
    /// VIS file.
    Vis => { ext: "vis", type_id: 3001 },
    /// LTR file.
    Ltr => { ext: "ltr", type_id: 2036 },
    /// TXI sidecar text.
    Txi => { ext: "txi", type_id: 2022 },
    /// TPC texture.
    Tpc => { ext: "tpc", type_id: 3007 },
    /// TGA texture.
    Tga => { ext: "tga", type_id: 3 },
    /// DDS texture.
    Dds => { ext: "dds", type_id: 2033 },
    /// WAV (including KotOR-obfuscated variants).
    Wav => { ext: "wav", type_id: 4 },
    /// BWM walkmesh.
    Bwm => { ext: "bwm", type_id: 3005 },
    /// WOK walkmesh extension.
    Wok => { ext: "wok", type_id: 2016 },
    /// DWK door walkmesh: the same BWM binary layout as WOK.
    Dwk => { ext: "dwk", type_id: 2052 },
    /// PWK placeable walkmesh: the same BWM binary layout as WOK.
    Pwk => { ext: "pwk", type_id: 2053 },
    /// MDL model.
    Mdl => { ext: "mdl", type_id: 2002 },
    /// MDX vertex data (companion to MDL).
    Mdx => { ext: "mdx", type_id: 3008 },
    /// NCS compiled script.
    Ncs => { ext: "ncs", type_id: 2010 },
    /// NSS script source.
    Nss => { ext: "nss", type_id: 2009 },
    /// GUI layout blueprint.
    Gui => { ext: "gui", type_id: 2047 },
    /// ITP palette definition.
    Itp => { ext: "itp", type_id: 2030 },
    /// BIC player-character record.
    Bic => { ext: "bic", type_id: 2015 },
    /// BTI item blueprint template.
    Bti => { ext: "bti", type_id: 2024 },
    /// BTC creature blueprint template.
    Btc => { ext: "btc", type_id: 2026 },
}

/// Lossless resource type code wrapper for binary table entries.
///
/// This preserves unknown numeric IDs during parse/write roundtrips while still
/// allowing access to known [`ResourceType`] values when possible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ResourceTypeCode(u16);

impl ResourceTypeCode {
    /// Creates a type code from raw on-disk numeric value.
    pub const fn from_raw_id(raw_id: u16) -> Self {
        Self(raw_id)
    }

    /// Returns the raw on-disk numeric value.
    pub const fn raw_id(self) -> u16 {
        self.0
    }

    /// Returns the known resource type for this code when available.
    pub const fn known_type(self) -> Option<ResourceType> {
        ResourceType::from_type_id(self.0)
    }

    /// Returns `true` when this code maps to a known resource type.
    pub const fn is_known(self) -> bool {
        self.known_type().is_some()
    }
}

impl From<ResourceType> for ResourceTypeCode {
    fn from(value: ResourceType) -> Self {
        Self(value.type_id())
    }
}

impl From<u16> for ResourceTypeCode {
    fn from(value: u16) -> Self {
        Self::from_raw_id(value)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{ResourceType, ResourceTypeCode, NOT_AN_ENGINE_ID};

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

    /// Every engine type round-trips through its id.
    #[test]
    fn all_type_ids_roundtrip() {
        let mut checked = 0;
        for resource_type in ResourceType::ALL {
            if resource_type.type_id() >= NOT_AN_ENGINE_ID {
                continue;
            }
            assert_eq!(
                ResourceType::from_type_id(resource_type.type_id()),
                Some(*resource_type)
            );
            checked += 1;
        }
        assert!(
            checked > 30,
            "only {checked} types, too few to have tested this"
        );
    }

    /// And no type this API numbers itself comes back from an id.
    ///
    /// The property that keeps a made-up number out of a container: nothing an
    /// archive index holds can map to a type the engine never files in one.
    #[test]
    fn types_with_no_engine_id_never_come_back_from_one() {
        let ours: Vec<ResourceType> = ResourceType::ALL
            .iter()
            .copied()
            .filter(|kind| kind.type_id() >= NOT_AN_ENGINE_ID)
            .collect();
        assert!(
            ours.contains(&ResourceType::Bik),
            "the band holds no type that motivated it: {ours:?}"
        );
        for kind in ours {
            assert_eq!(
                ResourceType::from_type_id(kind.type_id()),
                None,
                "{kind:?} can be reached from a number in a container index"
            );
        }
    }

    #[test]
    fn type_ids_are_unique_for_known_types() {
        let mut ids = HashSet::new();
        for resource_type in ResourceType::ALL {
            if *resource_type == ResourceType::Invalid {
                continue;
            }
            assert!(
                ids.insert(resource_type.type_id()),
                "duplicate type id for {:?}",
                resource_type
            );
        }
    }

    #[test]
    fn extensions_are_unique_for_known_types() {
        let mut extensions = HashSet::new();
        for resource_type in ResourceType::ALL {
            if *resource_type == ResourceType::Invalid {
                continue;
            }
            assert!(
                extensions.insert(resource_type.extension()),
                "duplicate extension for {:?}",
                resource_type
            );
        }
    }

    #[test]
    fn unknown_type_code_is_preserved() {
        let code = ResourceTypeCode::from_raw_id(42424);
        assert_eq!(code.raw_id(), 42424);
        assert_eq!(code.known_type(), None);
        assert!(!code.is_known());
    }

    #[test]
    fn known_type_code_maps_back_to_resource_type() {
        let code = ResourceTypeCode::from(ResourceType::TwoDa);
        assert_eq!(code.raw_id(), 2017);
        assert_eq!(code.known_type(), Some(ResourceType::TwoDa));
    }

    #[test]
    fn num_enum_try_from_preserves_known_and_invalid_values() {
        assert_eq!(ResourceType::try_from(2017_u16), Ok(ResourceType::TwoDa));
        assert_eq!(ResourceType::try_from(65535_u16), Ok(ResourceType::Invalid));
    }

    #[test]
    fn num_enum_try_from_rejects_unknown_values() {
        assert!(ResourceType::try_from(42424_u16).is_err());
    }
}
