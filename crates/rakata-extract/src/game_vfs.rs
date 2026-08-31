//! Tiered, owned game-install VFS.
//!
//! [`GameVfs`] mounts a game install with [`GameVfs::from_game_root`]
//! (loading `chitin.key` and the `Override/` directory) and walks
//! tiers from highest to lowest precedence to satisfy each
//! `(resref, type)` query.
//!
//! ## Tier precedence (highest first)
//! 0. Mounted save ([`GameVfs::mount_save`]), when one is mounted.
//!    Saved state is the player's actual world, so it outranks
//!    anything the install ships. Within the tier, the loaded
//!    module's saved `IFO` / `ARE` / `GIT` come first, then the
//!    save's flat session resources.
//! 1. Extra overrides (caller-pushed [`OverrideSource`]s; last pushed
//!    wins among them) via [`GameVfs::push_override`] /
//!    [`GameVfs::with_override`].
//! 2. Install `Override/` directory ([`OverrideSource::load_from_directory`]).
//! 3. Active module (composite of `.rim`, `_s.rim`, `_dlg.erf`,
//!    `.mod`) via [`GameVfs::load_module`].
//! 4. `chitin.key` / BIFs (seek-based read through [`Chitin`]).
//!
//! ## Which of these the engine warrants
//!
//! Tiers 2 through 4 follow the engine's own key-table walk, which
//! probes the override directory first and applies no per-resource-type
//! branching. A module is built from ERF and RIM archives, both of
//! which that walk places below the override directory, so `Override/`
//! outranking a loaded module is the engine's behaviour rather than a
//! convenience. Dropping a file into `Override/` to replace one a
//! module ships is the case the directory exists for.
//!
//! **Tiers 0 and 1 have no such warrant.** Neither a mounted save nor a
//! caller-pushed folder appears in that walk at all; both are this
//! crate's constructs, placed at the top because saved state is the
//! player's actual world and a caller pushing a folder is asking for it
//! to win. Do not read the whole list as traced engine order.
//!
//! The save tier only shadows the module resources a save actually
//! stores, and only for the module currently loaded. Everything else
//! a module needs (scripts, dialogue, layouts, blueprints) keeps
//! resolving from the override directory and below exactly as it would
//! with no save mounted.
//!
//! Enumeration ([`GameVfs::for_each_resource`] and its companions)
//! walks the same order with one extra tier, sweeping every other
//! module under `modules/` below the active one. See
//! [`GameVfs::for_each_resource`] for what that means for its contract.
//!
//! ## Sidecar Helpers
//! - [`GameVfs::resolve_texture_with_txi`] resolves a texture and
//!   then resolves an optional same-`resref` `TXI` sidecar via an
//!   independent tier walk (no same-container coupling).
//! - [`GameVfs::resolve_tpc_with_txi_handoff`] parses the TPC
//!   container and exposes header/payload/footer plus an embedded
//!   payload hint.
//! - [`GameVfs::resolve_mdl_with_mdx`] / `_handoff` do the same
//!   for MDL plus optional MDX vertex data.
//!
//! ## Case Sensitivity Policy
//! - Queries are case-insensitive via canonical
//!   [`ResRef`](rakata_core::ResRef) normalisation.
//! - Override collisions resolve deterministically:
//!   - canonical key: `(lowercase_resref, resource_type)`
//!   - tie-break: keep first entry after sorted source-label
//!     comparison
//!   - later duplicates are retained in collision metadata and
//!     ignored for lookup

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rakata_core::fs::find_case_insensitive_directory;

use rakata_core::{ResRef, ResRefError};
use rakata_core::{ResourceId, ResourceType, ResourceTypeCode};
use rakata_formats::erf::ErfBinaryError;
use rakata_formats::twoda::read_twoda_from_bytes;
use rakata_formats::{
    read_dds_from_bytes, read_mdl_from_bytes, read_tga_from_bytes, read_tpc_from_bytes, Mdl,
    MdlError, Tpc, TpcBinaryError,
};
use thiserror::Error;

use crate::chitin::{Chitin, ChitinError};
use crate::composite_module::{CompositeModule, CompositeModuleError, CompositeModuleSource};
use crate::save_source::SaveSource;
use crate::texture_packs::{TexturePackDefect, TexturePackSlot, TexturePacks, DEFAULT_QUALITY_ROW};

use crate::util::{cmp_ascii_case_insensitive, trace_debug, trace_warn};

/// The 2DA naming which texture archives a quality row mounts.
const TEXPACKS_RESREF: ResRef = match ResRef::const_new("texpacks") {
    Ok(resref) => resref,
    // Unreachable: an eight-character ASCII literal is inside every ResRef
    // limit. `expect` is not const, so the match spells out the same thing.
    Err(_) => panic!("\"texpacks\" is a valid resref"),
};

/// Source tier and tier-specific provenance for one
/// enumeration hit.
///
/// Distinct from [`ResolutionProvenance`] because enumeration
/// carries strictly more information: which extra-override layer
/// (by push index), which module under `modules/` (by name), or
/// which override-directory source label produced the hit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceOrigin {
    /// From a mounted `TexturePacks/` archive.
    TexturePack {
        /// The archive's name, as `texpacks.2da` spells it.
        archive: String,
        /// Which of the two packs it was.
        slot: TexturePackSlot,
    },
    /// From `chitin.key` / BIFs.
    Chitin {
        /// BIF index from the KEY entry.
        bif_index: u32,
        /// Packed resource id from the KEY entry.
        resource_id: ResourceId,
    },
    /// From the install's `Override/` directory.
    OverrideDir {
        /// Per-file source label (e.g. the filename).
        source_label: String,
    },
    /// From a caller-pushed extra [`OverrideSource`]. `tier_index`
    /// counts from 0 = first pushed.
    ExtraOverride {
        /// Index of this override in the push stack.
        tier_index: usize,
        /// Per-file source label from the override source.
        source_label: String,
    },
    /// From an enumerated module under `<game_root>/modules/`.
    Module {
        /// Module root name (e.g. `"danm13"`).
        name: String,
        /// Which composite source archive contributed the hit.
        source: CompositeModuleSource,
    },
    /// From the mounted save game.
    Save {
        /// Set when the hit came from the loaded module's saved state,
        /// naming the module it was stored under. `None` for the save's
        /// flat session resources.
        module: Option<ResRef>,
    },
}

/// Which of the two enumeration contracts a tier walk is serving.
///
/// The tiers are walked identically either way; only whether a resref that
/// has already been reported suppresses later copies differs. Keeping that
/// as one parameter of one walk means the two contracts cannot drift into
/// disagreeing about tier order or precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WalkMode {
    /// One entry per resref: exactly what `resolve` would return.
    Resolved,
    /// Every copy in every container, including resrefs that a resolution
    /// walk would report once and shadow thereafter.
    EveryCopy,
}

impl WalkMode {
    /// Whether this resref has already been reported and should be skipped.
    fn already_reported(self, seen: &std::collections::HashSet<ResRef>, resref: &ResRef) -> bool {
        match self {
            Self::Resolved => seen.contains(resref),
            Self::EveryCopy => false,
        }
    }

    /// Records a resref as reported. Deliberately separate from the check,
    /// because a tier that fails to read an entry must not mark it seen and
    /// mask the copy a lower tier could have supplied.
    fn record(self, seen: &mut std::collections::HashSet<ResRef>, resref: ResRef) {
        if self == Self::Resolved {
            seen.insert(resref);
        }
    }

    /// Combined check and record, for the tiers whose read cannot fail.
    fn reject(self, seen: &mut std::collections::HashSet<ResRef>, resref: ResRef) -> bool {
        match self {
            Self::Resolved => !seen.insert(resref),
            Self::EveryCopy => false,
        }
    }
}

/// Concrete provenance for a resolved resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolutionProvenance {
    /// Resource came from an override entry (the install's
    /// `Override/` directory or a caller-pushed extra
    /// [`OverrideSource`]).
    Override,
    /// Resource came from one composite module part.
    Composite(CompositeModuleSource),
    /// Resource came from a mounted `TexturePacks/` archive.
    ///
    /// Which of the two rather than the archive's name, so this stays `Copy`.
    /// The name is on the mounted pack, which
    /// [`GameVfs::texture_packs`] hands back.
    TexturePack(TexturePackSlot),
    /// Resource came from KEY/BIF lookup (the install's
    /// `chitin.key`).
    KeyBif {
        /// BIF index selected from KEY packed resource ID.
        bif_index: u32,
        /// Packed resource ID selected from KEY table.
        resource_id: ResourceId,
    },
    /// Resource came from the mounted save game.
    Save {
        /// Set when the hit came from a saved module's nested archive,
        /// naming the module it was stored under. `None` for the save's
        /// flat session resources.
        module: Option<ResRef>,
    },
}

impl ResolutionProvenance {
    /// Returns `true` when this hit came from an override entry.
    pub fn is_override(self) -> bool {
        match self {
            Self::Override => true,
            Self::Composite(_) => false,
            Self::TexturePack(_) => false,
            Self::KeyBif { .. } => false,
            Self::Save { .. } => false,
        }
    }

    /// Returns `true` when this hit came from the mounted save.
    pub fn is_save(self) -> bool {
        matches!(self, Self::Save { .. })
    }

    /// Returns `true` when this hit came from a `TexturePacks/` archive.
    pub fn is_texture_pack(self) -> bool {
        matches!(self, Self::TexturePack(_))
    }
}

/// Saved module state that enumeration leaves out.
///
/// A save holds state for every module the player visited, but only the loaded
/// module's copies are in play, so enumeration reports only those. This names
/// the rest so a caller can tell the difference between "the save has nothing
/// for that module" and "enumeration did not look".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveEnumerationExclusion {
    /// Modules with saved state that enumeration does not report, sorted.
    pub modules: Vec<ResRef>,
}

impl std::fmt::Display for SaveEnumerationExclusion {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "enumeration skips saved state for {} module(s) that are not loaded (",
            self.modules.len()
        )?;
        for (index, module) in self.modules.iter().enumerate() {
            if index > 0 {
                formatter.write_str(", ")?;
            }
            write!(formatter, "{module}")?;
        }
        formatter.write_str("); read per-module saved state through a mounted save instead")
    }
}

/// GameVfs output view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameVfsResult<'a> {
    /// Concrete source provenance.
    pub provenance: ResolutionProvenance,
    /// Canonical query resref.
    pub resref: ResRef,
    /// Raw on-disk resource type code.
    pub resource_type: ResourceTypeCode,
    /// Payload bytes (borrowed from in-memory sources, owned for seek-based).
    pub data: Cow<'a, [u8]>,
}

/// The tier that held a resource it could not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DefectTier {
    /// A mounted save's per-module archive.
    SaveModule,
    /// A mounted save's flat session resources.
    Save,
    /// The active module.
    Module,
    /// A module under `modules/` opened transiently during enumeration.
    TransientModule,
    /// One of the install's `TexturePacks/` archives.
    TexturePack,
    /// `chitin.key` and the BIFs behind it.
    Chitin,
}

/// A resource a tier holds and could not read.
///
/// The distinction this records is between a resource that is **not there** and
/// one that **is there and did not come back**. A resolver reports the first by
/// returning nothing, which is ordinary and needs no explanation. The second is
/// abnormal, and a bare `None` is indistinguishable from the first.
///
/// Named for the same thing [`SaveSource::defects`](crate::SaveSource::defects)
/// reports, because it is the same condition one layer up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionDefect {
    /// The resref that could not be read, where it is known.
    ///
    /// Always `Some` from a resolve, which fails while looking up a name it
    /// was given. `None` is possible during enumeration: a module iterator can
    /// fail on an entry without surfacing which entry it was, and inventing a
    /// name for it would be worse than admitting the gap.
    pub resref: Option<ResRef>,
    /// The resource type code being looked up.
    pub resource_type: ResourceTypeCode,
    /// Which tier held the unreadable entry.
    pub tier: DefectTier,
    /// The underlying error, rendered through its `Display`.
    ///
    /// A string rather than a typed error because the five tiers fail with five
    /// unrelated error types, and a caller asking "why did this not load" wants
    /// the sentence rather than a discriminant it would have to match on.
    pub reason: String,
}

/// The outcome of one tier walk: what was found, and what was unreadable.
///
/// `hit` is `None` both when nothing holds the resource and when everything
/// that holds it failed to read. `defects` is what tells those apart, so a
/// caller that cares checks [`Self::is_damaged`] before concluding a resource
/// is absent.
#[derive(Debug)]
pub struct Resolution<'a> {
    /// The winning tier's payload, if any tier produced one.
    pub hit: Option<GameVfsResult<'a>>,
    /// Every tier that held the resource and could not read it, in walk order.
    ///
    /// Non-empty is possible alongside a `Some` hit: a higher tier can fail and
    /// a lower one still answer, which is a successful lookup over a damaged
    /// install and worth surfacing rather than hiding behind the success.
    pub defects: Vec<ResolutionDefect>,
}

impl Resolution<'_> {
    /// Whether any tier holding this resource failed to read it.
    pub fn is_damaged(&self) -> bool {
        !self.defects.is_empty()
    }

    /// Whether the resource is genuinely absent rather than unreadable.
    ///
    /// The case a caller usually means by "not found": nothing produced it and
    /// nothing failed trying.
    pub fn is_absent(&self) -> bool {
        self.hit.is_none() && self.defects.is_empty()
    }
}

/// GameVfs output for a texture resource and optional TXI sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureWithTxiResult<'a> {
    /// Resolved texture resource.
    pub texture: GameVfsResult<'a>,
    /// Optional resolved TXI sidecar for the same `resref`, resolved through
    /// independent global precedence.
    pub txi: Option<GameVfsResult<'a>>,
}

/// GameVfs output for a TPC resource, parsed container payload, and optional
/// external TXI sidecar.
#[derive(Debug, Clone, PartialEq)]
pub struct TpcWithTxiHandoffResult<'a> {
    /// Resolved TPC resource plus optional external TXI sidecar.
    pub resolved: TextureWithTxiResult<'a>,
    /// Parsed TPC container with separated header/payload/footer.
    pub tpc: Tpc,
}

/// Conservative interpretation hint for TPC embedded payload bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TpcEmbeddedPayloadHint {
    /// Payload parses as a legacy DDS stream and starts with `DDS ` magic.
    DdsByMagic,
    /// Payload parses as TGA bytes.
    LikelyTga,
    /// Payload does not match currently recognized hints.
    Unknown,
}

impl<'a> TpcWithTxiHandoffResult<'a> {
    /// Returns a conservative hint for interpreting embedded payload bytes.
    pub fn embedded_payload_hint(&self) -> TpcEmbeddedPayloadHint {
        classify_tpc_embedded_payload(&self.tpc.payload)
    }
}

/// GameVfs output for an MDL model resource and optional MDX vertex data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdlWithMdxResult<'a> {
    /// Resolved MDL model resource.
    pub mdl: GameVfsResult<'a>,
    /// Optional resolved MDX vertex data for the same `resref`, resolved
    /// through independent global source precedence.
    pub mdx: Option<GameVfsResult<'a>>,
}

/// GameVfs output for a parsed MDL model with optional MDX vertex data.
#[derive(Debug, Clone, PartialEq)]
pub struct MdlWithMdxHandoffResult<'a> {
    /// Resolved MDL resource plus optional MDX companion.
    pub resolved: MdlWithMdxResult<'a>,
    /// Parsed MDL model (with MDX vertex data applied if MDX was resolved).
    pub model: Mdl,
}

/// One override entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverrideEntry {
    /// Resource name.
    pub resref: ResRef,
    /// Resource type.
    pub resource_type: ResourceTypeCode,
    /// Where the payload comes from.
    pub payload: OverridePayload,
    /// Stable source label (for deterministic collision tie-breaking).
    pub source_label: String,
}

/// Where an override entry's bytes live.
///
/// A directory override names a file and reads it when it is asked for. A
/// caller that built an entry from bytes it already had keeps them, because
/// there is no file to go back to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverridePayload {
    /// Bytes the caller supplied.
    Bytes(Vec<u8>),
    /// A file on disk, read on resolve.
    File(PathBuf),
}

impl OverrideEntry {
    /// This entry's bytes, reading the file if that is where they are.
    ///
    /// `None` when the entry names a file that will not read, which callers
    /// treat as the tier not having the resource. An override the index knows
    /// about and the disk no longer does is the ordinary way to reach that:
    /// the directory is listed once at mount and files can move afterwards.
    pub fn bytes(&self) -> Option<Cow<'_, [u8]>> {
        match &self.payload {
            OverridePayload::Bytes(bytes) => Some(Cow::Borrowed(bytes.as_slice())),
            OverridePayload::File(path) => std::fs::read(path).ok().map(Cow::Owned),
        }
    }
}

/// Input model used to build deterministic override sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverrideInput {
    /// Resource name (validated to [`ResRef`]).
    pub resref: String,
    /// Resource type.
    pub resource_type: ResourceTypeCode,
    /// Where the payload comes from.
    pub payload: OverridePayload,
    /// Stable source label used for deterministic ordering.
    pub source_label: String,
}

/// Collision metadata for duplicate canonical override keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverrideCollision {
    /// Canonical key `resref`.
    pub resref: ResRef,
    /// Canonical key resource type.
    pub resource_type: ResourceTypeCode,
    /// Label of kept entry.
    pub kept_source_label: String,
    /// Label of ignored duplicate entry.
    pub ignored_source_label: String,
}

/// The `Override/` tier, indexed by key with deterministic duplicate handling.
///
/// # What a directory override holds
///
/// Names and paths, not payloads. A modded installation's `Override/` runs to
/// gigabytes, almost all of it textures, and reading it at mount time made the
/// cost of opening anything proportional to how heavily somebody had modded
/// their game rather than to what was asked for. Bytes are read when a
/// resource is resolved, the way the `chitin.key` tier has always worked.
///
/// One consequence worth knowing: a file deleted between mounting and
/// resolving used to resolve anyway, from the copy held in memory, and now
/// does not. That is the more honest answer, and it is a behaviour change.
///
/// # Only one of the constructors mounts a game
///
/// [`load_from_directory`](Self::load_from_directory) is the only one with a
/// production caller. [`from_inputs`](Self::from_inputs),
/// [`add_entry`](Self::add_entry), [`add_payload`](Self::add_payload) and
/// [`GameVfs::push_override`] are used by tests and nothing else, to stand a
/// resource up without writing a file for it.
///
/// They are kept because only something with a path behind it can be lazy:
/// bytes handed in by a caller have no file to defer to. Saying which is which
/// is worth the lines, because two ways to build one of these with no sign of
/// which one a real install goes through is most of why the eager read here
/// went unquestioned for as long as it did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverrideSource {
    entries: Vec<OverrideEntry>,
    key_index: HashMap<(ResRef, ResourceTypeCode), usize>,
    collisions: Vec<OverrideCollision>,
}

impl OverrideSource {
    /// Creates an empty override source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds an override source from inputs already in hand.
    ///
    /// Inputs are sorted by source label (case-insensitive, then original text)
    /// before insertion to keep collision outcomes deterministic.
    ///
    /// Test-only in practice: no production code calls this, and a real
    /// install is mounted through [`Self::load_from_directory`].
    ///
    /// # Errors
    ///
    /// [`GameVfsError::InvalidResRef`] where an input's resref is not a valid
    /// one. Inputs accepted before it are already in the source, which is
    /// discarded along with the error.
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(level = "debug", skip(inputs))
    )]
    pub fn from_inputs(mut inputs: Vec<OverrideInput>) -> Result<Self, GameVfsError> {
        trace_debug!(input_count = inputs.len(), "building override source");
        inputs.sort_by(|a, b| {
            cmp_ascii_case_insensitive(&a.source_label, &b.source_label)
                .then(a.source_label.cmp(&b.source_label))
        });

        let mut source = Self::new();
        for input in inputs {
            source.add_payload(
                &input.resref,
                input.resource_type,
                input.payload,
                input.source_label,
            )?;
        }
        trace_debug!(
            entry_count = source.entries.len(),
            collision_count = source.collisions.len(),
            "built override source"
        );
        Ok(source)
    }

    /// Builds an override source by scanning a directory for loose
    /// resource files.
    ///
    /// Reads the top level of `path` only (the K1 engine ignores
    /// subdirectories under `Override/`). Each file's basename
    /// becomes the resref and its extension classifies the
    /// [`ResourceType`]. Files whose basename is not a valid
    /// [`ResRef`] or whose extension does not map to a known
    /// resource type are skipped silently, matching engine
    /// behaviour. Missing or empty directories return
    /// `Ok(Self::new())`.
    ///
    /// The path itself is matched case-insensitively. If the exact
    /// path does not exist, the function looks for a
    /// case-insensitive sibling under the parent directory (e.g. a
    /// caller asking for `Override/` matches an on-disk
    /// `override/`). This mirrors the engine's case-insensitive
    /// file lookup.
    ///
    /// Per-file source labels are derived from the filename so
    /// deterministic collision ordering is stable across runs on
    /// the same install.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::Io`] for an I/O failure other than the directory being
    /// absent, and [`GameVfsError::InvalidResRef`] where a filename is not a
    /// valid resref. A file whose extension names no resource type is skipped
    /// rather than reported.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", fields(path = %path.as_ref().display())))]
    pub fn load_from_directory(path: impl AsRef<Path>) -> Result<Self, GameVfsError> {
        let path = path.as_ref();

        // Case-insensitively resolve the directory under its parent.
        // An exact-case match wins because exact case matches
        // case-insensitively too; this also handles installs whose
        // `Override/` is cased differently (e.g. `override/` on
        // Linux mod copies).
        let resolved = path
            .parent()
            .zip(path.file_name().and_then(|n| n.to_str()))
            .map(|(parent, name)| {
                find_case_insensitive_directory(parent, name).map_err(|source| GameVfsError::Io {
                    path: parent.to_path_buf(),
                    source,
                })
            })
            .transpose()?
            .flatten();

        let Some(resolved) = resolved else {
            trace_debug!("override directory missing; returning empty source");
            return Ok(Self::new());
        };

        let read_dir = std::fs::read_dir(&resolved).map_err(|source| GameVfsError::Io {
            path: resolved.clone(),
            source,
        })?;

        let mut inputs = Vec::new();
        for entry in read_dir {
            let entry = entry.map_err(|source| GameVfsError::Io {
                path: path.to_path_buf(),
                source,
            })?;
            let file_path = entry.path();
            let file_type = entry.file_type().map_err(|source| GameVfsError::Io {
                path: file_path.clone(),
                source,
            })?;
            if !file_type.is_file() {
                continue;
            }

            let Some(extension) = file_path.extension().and_then(|ext| ext.to_str()) else {
                continue;
            };
            let resource_type = ResourceType::from_extension(extension);
            if resource_type == ResourceType::Invalid {
                continue;
            }

            let Some(stem) = file_path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            if ResRef::new(stem).is_err() {
                continue;
            }

            let source_label = entry.file_name().to_string_lossy().into_owned();
            inputs.push(OverrideInput {
                resref: stem.to_string(),
                resource_type: ResourceTypeCode::from(resource_type),
                payload: OverridePayload::File(file_path),
                source_label,
            });
        }

        Self::from_inputs(inputs)
    }

    /// Adds one override entry from bytes the caller already holds.
    ///
    /// Duplicate canonical keys are ignored after the first match and recorded
    /// in [`Self::collisions`].
    ///
    /// Test-only in practice, and the entry it adds cannot be lazy because
    /// there is no file behind it. [`Self::add_payload`] is the same thing
    /// with the choice made explicit.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::InvalidResRef`] when `resref` is not a valid one.
    pub fn add_entry(
        &mut self,
        resref: &str,
        resource_type: ResourceTypeCode,
        data: Vec<u8>,
        source_label: impl Into<String>,
    ) -> Result<(), GameVfsError> {
        self.add_payload(
            resref,
            resource_type,
            OverridePayload::Bytes(data),
            source_label,
        )
    }

    /// Adds one override entry, naming where its bytes come from.
    ///
    /// The same deterministic keep-first rule as [`Self::add_entry`]. A
    /// [`OverridePayload::File`] entry is not read here, so adding one costs a
    /// path rather than a payload.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::InvalidResRef`] when `resref` is not a valid one.
    pub fn add_payload(
        &mut self,
        resref: &str,
        resource_type: ResourceTypeCode,
        payload: OverridePayload,
        source_label: impl Into<String>,
    ) -> Result<(), GameVfsError> {
        #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(this, payload, source_label), fields(resref = resref, resource_type = resource_type.raw_id())))]
        fn add_entry_inner(
            this: &mut OverrideSource,
            resref: &str,
            resource_type: ResourceTypeCode,
            payload: OverridePayload,
            source_label: impl Into<String>,
        ) -> Result<(), GameVfsError> {
            let source_label = source_label.into();
            let canonical = ResRef::new(resref).map_err(|source| GameVfsError::InvalidResRef {
                value: resref.to_string(),
                source,
            })?;
            let key = (canonical, resource_type);

            if let Some(kept_index) = this.key_index.get(&key).copied() {
                trace_debug!(
                    kept_source = this.entries[kept_index].source_label.as_str(),
                    ignored_source = source_label.as_str(),
                    "override collision: deterministic keep-first rule applied"
                );
                this.collisions.push(OverrideCollision {
                    resref: canonical,
                    resource_type,
                    kept_source_label: this.entries[kept_index].source_label.clone(),
                    ignored_source_label: source_label,
                });
                return Ok(());
            }

            let index = this.entries.len();
            this.entries.push(OverrideEntry {
                resref: canonical,
                resource_type,
                payload,
                source_label,
            });
            this.key_index.insert(key, index);
            Ok(())
        }
        add_entry_inner(self, resref, resource_type, payload, source_label)
    }

    /// Returns all collision records.
    pub fn collisions(&self) -> &[OverrideCollision] {
        &self.collisions
    }

    /// Returns the number of entries currently held.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no entries are held.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns all entries as a borrowed slice in insertion order
    /// (post deterministic source-label sort).
    pub fn entries(&self) -> &[OverrideEntry] {
        &self.entries
    }

    /// Resolves one resource from the override source.
    ///
    /// Borrowed when the entry carries its own bytes, owned when it names a
    /// file, which is the same split [`GameVfsResult::data`] already makes for
    /// the seek-based tiers.
    ///
    /// A file that is named and will not read answers `None`, the same as one
    /// that is not there at all. The tier walk treats both as "this tier does
    /// not have it" and carries on to the next, which is what the engine does
    /// with an unreadable override.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, resource_type = resource_type.raw_id())))]
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<Cow<'_, [u8]>> {
        let entry = self
            .key_index
            .get(&(*resref, resource_type))
            .and_then(|index| self.entries.get(*index))?;
        let resolved = match &entry.payload {
            OverridePayload::Bytes(bytes) => Some(Cow::Borrowed(bytes.as_slice())),
            OverridePayload::File(path) => match std::fs::read(path) {
                Ok(bytes) => Some(Cow::Owned(bytes)),
                Err(_error) => {
                    trace_debug!(
                        path = %path.display(),
                        error = %_error,
                        "an override file named by the index would not read"
                    );
                    None
                }
            },
        };
        trace_debug!(resolved = resolved.is_some(), "override lookup complete");
        resolved
    }
}

/// Tiered, owned game-install VFS.
///
/// Tiers, highest precedence first:
/// 1. Extra overrides pushed by the caller (last-pushed wins among
///    them) via [`Self::push_override`] / [`Self::with_override`].
/// 2. The game install's `Override/` directory loaded at
///    [`Self::from_game_root`] time.
/// 3. Active module (`CompositeModule`), mounted by
///    [`Self::load_module`] and cleared by [`Self::unload_module`].
/// 4. `chitin.key` / BIFs.
///
/// The last three follow the engine's own key-table walk; the caller-pushed
/// tier above them does not appear in it. See the [module docs](self) for
/// which tiers that order is evidence for and which are this crate's own.
///
/// Build with [`Self::new`] for tests / synthetic setups, or
/// [`Self::from_game_root`] to mount a real game install's chitin
/// + Override/ tier.
// Not Clone: the active module owns archive file handles. Nothing clones a
// mounted VFS, and sharing one would want an Arc rather than a duplicate.
#[derive(Debug, Default)]
pub struct GameVfs {
    game_root: Option<PathBuf>,
    /// `<game_root>/modules/` resolved case-insensitively at
    /// [`Self::from_game_root`] time. Cached because every public
    /// method that touches modules (`load_module`, `open_module`,
    /// `list_modules`, `module_files`, the tier-3 walk in
    /// `walk_tiers`) needs it, and `find_case_insensitive_directory`
    /// scans the install root on each call.
    modules_dir: Option<PathBuf>,
    chitin: Option<Chitin>,
    override_dir: OverrideSource,
    extra_overrides: Vec<OverrideSource>,
    active_module: Option<CompositeModule>,
    /// The install's `TexturePacks/` archives, open but unread.
    ///
    /// Mounted at `from_game_root` because nothing about them changes with
    /// the active module, and left empty by `new` along with every other
    /// install-backed tier.
    texture_packs: TexturePacks,
    /// Archives `texpacks.2da` named that would not open.
    texture_pack_defects: Vec<TexturePackDefect>,
    save: Option<SaveSource>,
}

impl GameVfs {
    /// Creates an empty VFS.
    ///
    /// All tiers start empty. Useful for tests and synthetic setups
    /// where the caller controls exactly what's in scope.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a resolver mounted on a game install.
    ///
    /// Loads `chitin.key` from `<game_root>/chitin.key` (matched
    /// case-insensitively) and the `Override/` directory if present
    /// (also matched case-insensitively). The active module starts
    /// empty.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::ChitinLoad`] when `game_root` holds no readable
    /// `chitin.key`, which is the test for whether it is a game root at all.
    /// [`GameVfsError::Io`] or [`GameVfsError::InvalidResRef`] from reading
    /// `Override/`. An absent override directory is not an error.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", fields(game_root = %game_root.as_ref().display())))]
    pub fn from_game_root(game_root: impl AsRef<Path>) -> Result<Self, GameVfsError> {
        let game_root = game_root.as_ref().to_path_buf();
        let chitin = Chitin::read_from_root(&game_root)?;
        // `texpacks.2da` names the archives, so it is read before they are
        // mounted. It lives in chitin on every install seen; an override copy
        // is not consulted, because the override tier is a `GameVfs` concern
        // and there is no `GameVfs` yet at this point.
        let texpacks = chitin
            .key_file()
            .resource_entry(
                &TEXPACKS_RESREF,
                ResourceTypeCode::from(ResourceType::TwoDa),
            )
            .and_then(|entry| {
                chitin
                    .key_file()
                    .read_resource_by_seek(entry.resource_id.bif_index(), entry.resource_id)
                    .ok()
            })
            .and_then(|bytes| read_twoda_from_bytes(&bytes).ok());
        let (texture_packs, texture_pack_defects) =
            TexturePacks::mount(&game_root, texpacks.as_ref(), DEFAULT_QUALITY_ROW);
        let override_path = game_root.join("override");
        let override_dir = OverrideSource::load_from_directory(&override_path)?;
        let modules_dir = find_case_insensitive_directory(&game_root, "modules")
            .map_err(|source| GameVfsError::Io {
                path: game_root.clone(),
                source,
            })?
            .unwrap_or_else(|| game_root.join("modules"));
        trace_debug!(
            override_entries = override_dir.len(),
            "resolver mounted on game root"
        );
        Ok(Self {
            game_root: Some(game_root),
            modules_dir: Some(modules_dir),
            chitin: Some(chitin),
            override_dir,
            extra_overrides: Vec::new(),
            active_module: None,
            texture_packs,
            texture_pack_defects,
            save: None,
        })
    }

    /// The mounted `TexturePacks/` archives.
    pub fn texture_packs(&self) -> &TexturePacks {
        &self.texture_packs
    }

    /// Archives `texpacks.2da` named that would not open.
    ///
    /// Empty on an install with no `TexturePacks/` directory, which is not a
    /// defect: a stripped copy simply has no textures. Non-empty means the
    /// table named an archive and opening it failed.
    pub fn texture_pack_defects(&self) -> &[TexturePackDefect] {
        &self.texture_pack_defects
    }

    /// Returns the game root the VFS was built from, when
    /// applicable.
    pub fn game_root(&self) -> Option<&Path> {
        self.game_root.as_deref()
    }

    /// Returns the loaded `chitin.key` wrapper, when present.
    pub fn chitin(&self) -> Option<&Chitin> {
        self.chitin.as_ref()
    }

    /// Returns the mounted save, when one is.
    ///
    /// The accessor the other tiers have. A caller wanting to enumerate what a
    /// save holds rather than resolve one name out of it needs the index
    /// itself, and asking the tier walk would answer for the install too.
    pub fn save(&self) -> Option<&SaveSource> {
        self.save.as_ref()
    }

    /// Returns the `Override/` directory contents (empty when no
    /// directory was loaded).
    pub fn override_dir(&self) -> &OverrideSource {
        &self.override_dir
    }

    /// Returns extra overrides pushed by the caller, in push order.
    /// The last entry has the highest precedence.
    pub fn extra_overrides(&self) -> &[OverrideSource] {
        &self.extra_overrides
    }

    /// Returns the root name of the currently active module, when
    /// one is mounted (e.g. `"danm13"` after `load_module("danm13")`).
    pub fn active_module(&self) -> Option<&str> {
        self.active_module
            .as_ref()
            .map(CompositeModule::module_root)
    }

    /// Returns the active module bundle directly, when one is
    /// mounted. Use this when you need to inspect the composite's
    /// per-source provenance; otherwise [`Self::active_module`]
    /// gives you just the name.
    pub fn active_module_handle(&self) -> Option<&CompositeModule> {
        self.active_module.as_ref()
    }

    /// Layers an extra override source on top of the existing tiers.
    ///
    /// Subsequent pushes stack: the last `push_override` call has
    /// the highest precedence among extras.
    ///
    /// Test-only in practice. A mounted install gets its override tier from
    /// [`OverrideSource::load_from_directory`] inside
    /// [`Self::from_game_root`].
    pub fn push_override(&mut self, source: OverrideSource) {
        self.extra_overrides.push(source);
    }

    /// Layers an extra override source on top and returns `self`
    /// (builder form of [`Self::push_override`]).
    pub fn with_override(mut self, source: OverrideSource) -> Self {
        self.push_override(source);
        self
    }

    /// Mounts a module from `<game_root>/modules/` as the active
    /// module tier.
    ///
    /// `name` is the module root (e.g. `"danm13"`, `"m01aa"`); the
    /// loader walks the modules directory for `{name}.rim`,
    /// `{name}_s.rim`, `{name}_dlg.erf`, `{name}.mod` and composes
    /// the bundle. The `modules/` directory is matched
    /// case-insensitively the same way `Override/` is in
    /// [`Self::from_game_root`].
    ///
    /// Idempotent: calling `load_module` again replaces whatever was
    /// previously active. Reloading the same name re-reads from
    /// disk.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::NoGameRoot`] when the VFS was constructed via
    /// [`Self::new`] rather than [`Self::from_game_root`],
    /// [`GameVfsError::ModuleNotFound`] when no source files exist for `name`
    /// under `modules/`, and [`GameVfsError::Module`] when they exist and one
    /// will not read or parse. Any of the three leaves the previously active
    /// module mounted.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(name = name)))]
    pub fn load_module(&mut self, name: &str) -> Result<(), GameVfsError> {
        let modules_dir = self
            .modules_dir()
            .ok_or(GameVfsError::NoGameRoot)?
            .to_path_buf();
        self.load_module_at(modules_dir, name)
    }

    /// Clears the active module tier.
    ///
    /// No-op when no module is loaded.
    pub fn unload_module(&mut self) {
        if let Some(_m) = self.active_module.take() {
            trace_debug!(module = _m.module_root(), "active module unmounted");
        }
    }

    /// Mounts a save game's archive as the top resolution tier.
    ///
    /// `path` points at the save's `SAVEGAME.sav`; locating that file inside a
    /// save folder belongs to the save domain, not here.
    ///
    /// Mounting does **not** load a module. A save carries state for every
    /// module the player visited, and the engine only puts a module's saved
    /// state in play once that module is loaded, so pairing a mount with
    /// [`Self::load_module`] is the caller's decision. Until a module is
    /// loaded, only the save's flat session resources resolve.
    ///
    /// Idempotent: mounting again replaces whatever save was mounted before.
    ///
    /// # Errors
    ///
    /// Returns [`GameVfsError::SaveMount`] when the archive cannot be opened
    /// or its tables will not parse. A save with damaged *entries* still
    /// mounts; inspect [`SaveSource::is_damaged`] for that.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(path = %path.as_ref().display())))]
    pub fn mount_save(&mut self, path: impl AsRef<Path>) -> Result<(), GameVfsError> {
        let path = path.as_ref();
        let save = SaveSource::open(path).map_err(|source| GameVfsError::SaveMount {
            path: path.to_path_buf(),
            source,
        })?;
        trace_debug!(modules = save.module_count(), "save mounted");
        self.save = Some(save);
        Ok(())
    }

    /// Unmounts the save tier, restoring pre-mount resolution.
    ///
    /// Independent of module state: a module loaded while the save was mounted
    /// stays loaded and keeps resolving from `modules/`.
    pub fn unmount_save(&mut self) {
        if self.save.take().is_some() {
            trace_debug!("save unmounted");
        }
    }

    /// Returns the mounted save, when one is mounted.
    pub fn mounted_save(&self) -> Option<&SaveSource> {
        self.save.as_ref()
    }

    /// Reports the saved module state that enumeration will not include.
    ///
    /// Returns `None` when nothing is being skipped: no save is mounted, or
    /// the save's only saved module is the one currently loaded. Otherwise the
    /// named modules have saved state that [`Self::for_each_resource`] and
    /// [`Self::for_each_resource_pair`] will not report, because no
    /// [`Self::resolve`] call returns it either.
    ///
    /// Callers that need per-module saved state should go through
    /// `rakata-save`'s mounted-save view rather than enumeration.
    pub fn enumeration_exclusions(&self) -> Option<SaveEnumerationExclusion> {
        let save = self.save.as_ref()?;
        let loaded = self
            .active_module
            .as_ref()
            .and_then(|module| ResRef::new(module.module_root()).ok());
        let mut modules: Vec<ResRef> = save
            .modules()
            .filter(|module| Some(**module) != loaded)
            .copied()
            .collect();
        if modules.is_empty() {
            return None;
        }
        modules.sort_unstable();
        Some(SaveEnumerationExclusion { modules })
    }

    /// Opens a module by name without touching `active_module`.
    ///
    /// Looks under `<game_root>/modules/` (case-insensitive),
    /// constructs a [`CompositeModule`] for `name`, and returns it
    /// without changing the VFS's active-module tier. The natural
    /// shape for catalogue work (asset browsers, mod-conflict
    /// inspection, save-editor visited-modules walks) where you
    /// want one module's contents without committing to mounting
    /// it.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::NoGameRoot`] when the VFS has no game root,
    /// [`GameVfsError::ModuleNotFound`] when no archive files exist for
    /// `name`, and [`GameVfsError::Module`] when they exist and one will not
    /// read or parse. The VFS is untouched either way.
    pub fn open_module(&self, name: &str) -> Result<CompositeModule, GameVfsError> {
        let modules_dir = self.modules_dir().ok_or(GameVfsError::NoGameRoot)?;
        match CompositeModule::load_from_directory(modules_dir, name) {
            Ok(m) => Ok(m),
            Err(CompositeModuleError::MissingAllSources { module_root }) => {
                Err(GameVfsError::ModuleNotFound { name: module_root })
            }
            Err(other) => Err(other.into()),
        }
    }

    /// Opens and activates a module from an arbitrary directory.
    ///
    /// Mirrors [`Self::load_module`] but takes `directory` instead
    /// of using `<game_root>/modules/`. Useful for testing, for
    /// loading a module file set that's been extracted outside the
    /// canonical install layout, or for mod-development workflows
    /// that keep work-in-progress modules in a build directory.
    ///
    /// The active-module tier is replaced with the new bundle, the
    /// same as `load_module` does.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::ModuleNotFound`] when no archive files exist for `name`
    /// under `directory`, and [`GameVfsError::Module`] when they exist and one
    /// will not read or parse. Either leaves the previously active module
    /// mounted, since the swap happens only after the bundle is built.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(directory = %directory.as_ref().display(), name = name)))]
    pub fn load_module_at(
        &mut self,
        directory: impl AsRef<Path>,
        name: &str,
    ) -> Result<(), GameVfsError> {
        let directory = directory.as_ref();
        let module = match CompositeModule::load_from_directory(directory, name) {
            Ok(m) => m,
            Err(CompositeModuleError::MissingAllSources { module_root }) => {
                return Err(GameVfsError::ModuleNotFound { name: module_root });
            }
            Err(other) => return Err(other.into()),
        };
        trace_debug!(
            module = module.module_root(),
            "active module mounted from explicit directory"
        );
        self.active_module = Some(module);
        Ok(())
    }

    /// Returns the `<game_root>/modules/` directory path, resolved
    /// case-insensitively at [`Self::from_game_root`] time. Returns
    /// `None` when the VFS has no game root.
    ///
    /// Falls back to the literal `<game_root>/modules` join when no
    /// such directory exists on disk at construction; this lets
    /// callers compose paths even on a pristine install layout
    /// without a modules folder.
    pub fn modules_dir(&self) -> Option<&Path> {
        self.modules_dir.as_deref()
    }

    /// Returns the canonical module root names discoverable under
    /// `<game_root>/modules/`, sorted and deduplicated.
    ///
    /// Each name has the suffix stripped (`.rim`, `_s.rim`,
    /// `_a.rim`, `_adx.rim`, `_dlg.erf`, `.mod`), so a directory
    /// containing `danm13.rim` + `danm13_s.rim` + `danm13_dlg.erf`
    /// yields `["danm13"]` rather than three entries. Empty result
    /// when no `modules/` directory exists.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::NoGameRoot`] when the VFS has no game root, and
    /// [`GameVfsError::Io`] for a real filesystem failure such as a
    /// permissions refusal. An absent `modules/` is not one.
    pub fn list_modules(&self) -> Result<Vec<String>, GameVfsError> {
        use std::collections::BTreeSet;
        let modules_dir = self.modules_dir().ok_or(GameVfsError::NoGameRoot)?;
        let read_dir = match std::fs::read_dir(modules_dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => {
                return Err(GameVfsError::Io {
                    path: modules_dir.to_path_buf(),
                    source,
                });
            }
        };
        let suffixes = ["_s.rim", "_dlg.erf", "_a.rim", "_adx.rim", ".rim", ".mod"];
        let mut names: BTreeSet<String> = BTreeSet::new();
        for entry in read_dir {
            let entry = entry.map_err(|source| GameVfsError::Io {
                path: modules_dir.to_path_buf(),
                source,
            })?;
            let file_name = entry.file_name();
            let Some(filename) = file_name.to_str() else {
                continue;
            };
            let lower = filename.to_ascii_lowercase();
            for suffix in suffixes {
                if let Some(stem) = lower.strip_suffix(suffix) {
                    if !stem.is_empty() {
                        names.insert(stem.to_string());
                    }
                    break;
                }
            }
        }
        Ok(names.into_iter().collect())
    }

    /// Returns `true` when at least one archive file exists for
    /// `name` under `<game_root>/modules/`.
    ///
    /// Convenience check that avoids the
    /// `list_modules()?.iter().any(...)` boilerplate when a caller
    /// just wants to know whether a module is loadable before
    /// committing to it. Probes the six candidate suffixes
    /// (`_dlg.erf`, `_s.rim`, `_a.rim`, `_adx.rim`, `.rim`, `.mod`)
    /// directly so the cost is one stat per suffix rather than a
    /// full `modules/` enumeration.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::NoGameRoot`] when the VFS has no game root. A module
    /// that is not there answers `Ok(false)`.
    pub fn has_module(&self, name: &str) -> Result<bool, GameVfsError> {
        use rakata_core::fs::find_case_insensitive_file;
        let modules_dir = self.modules_dir().ok_or(GameVfsError::NoGameRoot)?;
        let candidates = [
            format!("{name}_dlg.erf"),
            format!("{name}_s.rim"),
            format!("{name}_a.rim"),
            format!("{name}_adx.rim"),
            format!("{name}.rim"),
            format!("{name}.mod"),
        ];
        for candidate in candidates {
            match find_case_insensitive_file(modules_dir, &candidate) {
                Ok(Some(_)) => return Ok(true),
                Ok(None) => continue,
                Err(source) => {
                    return Err(GameVfsError::Io {
                        path: modules_dir.to_path_buf(),
                        source,
                    });
                }
            }
        }
        Ok(false)
    }

    /// Returns every archive file path that contributes to the
    /// named module under `<game_root>/modules/`, in the engine's
    /// canonical precedence order (`_dlg.erf`, `_s.rim`,
    /// `_a.rim`/`_adx.rim`/`.rim`, `.mod`).
    ///
    /// File matching is case-insensitive on both the suffix and
    /// the module-root stem, so a `Danm13.RIM` on disk matches
    /// `module_files("danm13")`. Empty result when none of the
    /// suffix files exist, and empty rather than an error when the
    /// VFS has no game root at all.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::Io`] for a real filesystem failure such as a
    /// permissions refusal.
    pub fn module_files(&self, name: &str) -> Result<Vec<PathBuf>, GameVfsError> {
        use rakata_core::fs::find_case_insensitive_file;
        let Some(modules_dir) = self.modules_dir() else {
            return Err(GameVfsError::NoGameRoot);
        };
        // Engine precedence: dialog ERF first, then supplemental
        // RIM, then area RIMs in order, then base RIM, then module
        // mod ERF. Mirrors CompositeModule::load_from_directory's
        // probe order.
        let candidates = [
            format!("{name}_dlg.erf"),
            format!("{name}_s.rim"),
            format!("{name}_a.rim"),
            format!("{name}_adx.rim"),
            format!("{name}.rim"),
            format!("{name}.mod"),
        ];
        let mut found = Vec::new();
        for candidate in candidates {
            match find_case_insensitive_file(modules_dir, &candidate) {
                Ok(Some(path)) => found.push(path),
                Ok(None) => continue,
                Err(source) => {
                    return Err(GameVfsError::Io {
                        path: modules_dir.to_path_buf(),
                        source,
                    });
                }
            }
        }
        Ok(found)
    }

    /// Yields every resource of `resource_type` across every tier:
    /// chitin, override directory, extra overrides, and every
    /// module under `modules/`.
    ///
    /// Deduplicates by resref. First hit wins, walking in tier
    /// precedence order (extras → override directory → active module →
    /// modules under `modules/` → chitin). The callback fires
    /// with the winning bytes and the [`ResourceOrigin`] of the hit.
    /// `active_module` is not mutated.
    ///
    /// The override directory sits above the transient module sweep as well as
    /// above the active module. [`Self::resolve`] never consults a transient
    /// module, so nothing it could return comes from there, and this walk
    /// reports the set `resolve` could return.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::NoGameRoot`] if the VFS has no game root and there are
    /// modules to enumerate, and [`GameVfsError::Module`] when a module under
    /// `modules/` will not open. An empty `extra_overrides` and a missing
    /// `chitin` or `override_dir` surface as zero callback calls rather than
    /// an error. The walk stops at the first failure, so the callback has
    /// already run for everything reached before it.
    ///
    /// A mounted save participates, because this enumerates the set of
    /// resources [`Self::resolve`] can currently return: the save's flat
    /// session resources, and the loaded module's saved copies *instead of*
    /// the install's, one entry per resource rather than both.
    ///
    /// Saved copies belonging to modules that are not loaded are left out,
    /// permanently. No `resolve` call returns them, so reporting them would
    /// not be a more complete enumeration but a different question. That
    /// question is also not answerable in this shape: resrefs are not unique
    /// inside a save, so two visited modules can each hold a different area of
    /// the same name and a flat `(resref, bytes)` stream cannot carry both.
    /// [`Self::enumeration_exclusions`] names what is being skipped;
    /// `rakata-save`'s mounted-save view is where per-module saved state
    /// belongs.
    ///
    /// # This reports each resref once
    ///
    /// Two containers holding the same resref yield one callback, not two,
    /// because that is what resolution means. For counting or cataloguing,
    /// where a `module.ifo` in every module should be a hundred results
    /// rather than one, use [`Self::for_each_resource_copy`].
    pub fn for_each_resource<F>(
        &self,
        resource_type: ResourceType,
        mut callback: F,
    ) -> Result<Vec<ResolutionDefect>, GameVfsError>
    where
        F: FnMut(&ResRef, &[u8], ResourceOrigin),
    {
        self.walk_tiers(
            resource_type,
            WalkMode::Resolved,
            |resref, data, origin, _module_ctx| {
                callback(resref, data, origin);
            },
        )
    }

    /// Yields **every copy** of `resource_type` in every container, including
    /// resrefs a resolution walk reports once and shadows thereafter.
    ///
    /// This is the survey contract, and it answers a different question from
    /// [`Self::for_each_resource`]. That one enumerates what
    /// [`Self::resolve`] can return, so it reports each resref once and the
    /// shadowed copies never appear. This one reports each copy, so a resref
    /// present in a hundred modules yields a hundred times.
    ///
    /// Reach for this when counting or cataloguing rather than resolving.
    /// Every module carries a `module.ifo`, so a resolution walk sees one and
    /// a survey sees one per module; the same collision hides area and
    /// instance files that different modules happen to name alike.
    ///
    /// The [`ResourceOrigin`] passed to the callback is what disambiguates
    /// them: [`ResourceOrigin::Module`] names the module a copy came from, so
    /// two same-named areas stay distinguishable.
    ///
    /// # Errors
    ///
    /// The same as [`Self::for_each_resource`], since the tier walk is the
    /// same one.
    ///
    /// A mounted save participates on the same terms as it does there, which
    /// means saved copies of modules that are not loaded stay excluded. That
    /// is a property of what the VFS has mounted rather than of this
    /// contract; see [`Self::enumeration_exclusions`].
    pub fn for_each_resource_copy<F>(
        &self,
        resource_type: ResourceType,
        mut callback: F,
    ) -> Result<Vec<ResolutionDefect>, GameVfsError>
    where
        F: FnMut(&ResRef, &[u8], ResourceOrigin),
    {
        self.walk_tiers(
            resource_type,
            WalkMode::EveryCopy,
            |resref, data, origin, _module_ctx| {
                callback(resref, data, origin);
            },
        )
    }

    /// Yields every primary resource of `primary_type` alongside
    /// its optional same-resref companion of `companion_type`.
    ///
    /// Used for paired formats like MDL+MDX where consumers want to
    /// pull both together. Same dedup + tier coverage as
    /// [`Self::for_each_resource`]. The companion lookup mirrors the
    /// tier walk the engine would do *if the primary's tier were
    /// active*: a primary yielded from the active module or a
    /// transient module under `modules/` resolves its companion
    /// against that same module first before falling through to
    /// `Override/` and chitin. Primaries from other tiers resolve
    /// companions via the standard [`Self::resolve`] walk.
    ///
    /// # Errors
    ///
    /// The same as [`Self::for_each_resource`]. A primary whose companion is
    /// absent is yielded with `None` rather than skipped or reported.
    pub fn for_each_resource_pair<F>(
        &self,
        primary_type: ResourceType,
        companion_type: ResourceType,
        mut callback: F,
    ) -> Result<Vec<ResolutionDefect>, GameVfsError>
    where
        F: FnMut(&ResRef, &[u8], Option<&[u8]>, ResourceOrigin),
    {
        let companion_code = ResourceTypeCode::from(companion_type);
        // The companion lookup is a second walk per primary, so it needs its
        // own sink; walk_tiers cannot lend out the one it is filling.
        let mut companion_defects = Vec::new();
        let mut defects = self.walk_tiers(
            primary_type,
            WalkMode::Resolved,
            |resref, data, origin, module_ctx| {
                let companion = self.resolve_with_module_override(
                    resref,
                    companion_code,
                    module_ctx.or(self.active_module.as_ref()),
                    &mut companion_defects,
                );
                let companion_data = companion.as_ref().map(|r| r.data.as_ref());
                callback(resref, data, companion_data, origin);
            },
        )?;
        defects.append(&mut companion_defects);
        Ok(defects)
    }

    /// Shared tier walk for [`Self::for_each_resource`],
    /// [`Self::for_each_resource_pair`] and
    /// [`Self::for_each_resource_copy`].
    ///
    /// The callback receives `module_ctx = Some(&module)` when the
    /// hit came from tier 3 (active module) or tier 4 (transient
    /// module under `modules/`), so the paired enumerator can do
    /// companion lookups against the right module. Other tiers pass
    /// `None`.
    ///
    /// The tier numbers here are this walk's own and do not line up with
    /// [`Self::resolve_with_module_override`]'s, which has no transient sweep.
    /// Both walks are hardcoded and share no ordering, so a change to one is
    /// not a change to the other.
    fn walk_tiers<F>(
        &self,
        resource_type: ResourceType,
        mode: WalkMode,
        mut callback: F,
    ) -> Result<Vec<ResolutionDefect>, GameVfsError>
    where
        F: FnMut(&ResRef, &[u8], ResourceOrigin, Option<&CompositeModule>),
    {
        use std::collections::HashSet;
        let type_code = ResourceTypeCode::from(resource_type);
        let mut seen: HashSet<ResRef> = HashSet::new();
        let mut defects: Vec<ResolutionDefect> = Vec::new();

        // Tier 0: the mounted save, walked in the same order the resolution
        // path checks it so enumeration reports exactly what `resolve` would
        // return. Saved copies of modules that are not loaded are left out on
        // purpose; see `Self::enumeration_exclusions`.
        if let Some(save) = &self.save {
            if let Some(module) = &self.active_module {
                if let Ok(module_ref) = ResRef::new(module.module_root()) {
                    if let Some(nested) = save.module(&module_ref) {
                        for (position, entry) in nested.entries().iter().enumerate() {
                            if entry.resource_type != type_code
                                || mode.already_reported(&seen, &entry.resref)
                            {
                                continue;
                            }
                            let data = match nested.read_entry(position) {
                                Ok(data) => data,
                                Err(error) => {
                                    trace_warn!(
                                        error = %error,
                                        "skipping unreadable saved module resource"
                                    );
                                    defects.push(ResolutionDefect {
                                        resref: Some(entry.resref),
                                        resource_type: type_code,
                                        tier: DefectTier::SaveModule,
                                        reason: error.to_string(),
                                    });
                                    continue;
                                }
                            };
                            mode.record(&mut seen, entry.resref);
                            callback(
                                &entry.resref,
                                &data,
                                ResourceOrigin::Save {
                                    module: Some(module_ref),
                                },
                                Some(module),
                            );
                        }
                    }
                }
            }

            // The save's own top-level entries. Not filtered to a known set:
            // both save writers sweep the whole working directory into the
            // archive, so incidental resources land here and `resolve` will
            // happily return them.
            for (position, entry) in save.archive().entries().iter().enumerate() {
                if entry.resource_type != type_code || mode.already_reported(&seen, &entry.resref) {
                    continue;
                }
                let data = match save.archive().read_entry(position) {
                    Ok(data) => data,
                    Err(error) => {
                        trace_warn!(error = %error, "skipping unreadable save resource");
                        defects.push(ResolutionDefect {
                            resref: Some(entry.resref),
                            resource_type: type_code,
                            tier: DefectTier::Save,
                            reason: error.to_string(),
                        });
                        continue;
                    }
                };
                mode.record(&mut seen, entry.resref);
                callback(
                    &entry.resref,
                    &data,
                    ResourceOrigin::Save { module: None },
                    None,
                );
            }
        }

        // Tier 1: extra overrides (last pushed has highest precedence).
        for (idx, source) in self.extra_overrides.iter().enumerate().rev() {
            for entry in source.entries() {
                if entry.resource_type != type_code {
                    continue;
                }
                if mode.reject(&mut seen, entry.resref) {
                    continue;
                }
                // Read here rather than at mount, so a sweep costs the type it
                // asked for rather than the whole directory. An entry whose
                // file has gone is skipped, matching what `resolve` answers.
                let Some(data) = entry.bytes() else { continue };
                callback(
                    &entry.resref,
                    &data,
                    ResourceOrigin::ExtraOverride {
                        tier_index: idx,
                        source_label: entry.source_label.clone(),
                    },
                    None,
                );
            }
        }

        // Tier 2: install override directory. Above both module tiers for the
        // same reason `resolve` puts it there: the engine probes the override
        // directory before any ERF or RIM. It sits above the transient sweep as
        // well, which is a choice rather than a consequence, because `resolve`
        // never consults a transient module and enumeration reports the set
        // `resolve` could return.
        for entry in self.override_dir.entries() {
            if entry.resource_type != type_code {
                continue;
            }
            if mode.reject(&mut seen, entry.resref) {
                continue;
            }
            let Some(data) = entry.bytes() else { continue };
            callback(
                &entry.resref,
                &data,
                ResourceOrigin::OverrideDir {
                    source_label: entry.source_label.clone(),
                },
                None,
            );
        }

        // Tier 3: active module.
        if let Some(module) = &self.active_module {
            for item in module.iter_resources(type_code) {
                // A resource whose bytes cannot be read is reported and
                // skipped; enumeration keeps walking the healthy remainder.
                let (resref, data, source) = match item {
                    Ok(item) => item,
                    Err(error) => {
                        trace_warn!(error = %error, "skipping unreadable module resource");
                        defects.push(ResolutionDefect {
                            resref: None,
                            resource_type: type_code,
                            tier: DefectTier::Module,
                            reason: error.to_string(),
                        });
                        continue;
                    }
                };
                if mode.reject(&mut seen, resref) {
                    continue;
                }
                callback(
                    &resref,
                    &data,
                    ResourceOrigin::Module {
                        name: module.module_root().to_string(),
                        source,
                    },
                    Some(module),
                );
            }
        }

        // Tier 4: every other module under modules/ (enumerated for
        // install-wide catalogue work). Each module opens
        // transiently; active_module is not touched. modules_dir() is
        // resolved once and reused across all per-module opens.
        if self.game_root.is_some() {
            let active_name = self
                .active_module
                .as_ref()
                .map(CompositeModule::module_root);
            let modules_dir = self.modules_dir().ok_or(GameVfsError::NoGameRoot)?;
            let module_names = self.list_modules()?;
            for name in module_names {
                if Some(name.as_str()) == active_name {
                    continue;
                }
                let module = match CompositeModule::load_from_directory(modules_dir, &name) {
                    Ok(m) => m,
                    Err(CompositeModuleError::MissingAllSources { .. }) => continue,
                    Err(other) => return Err(other.into()),
                };
                for item in module.iter_resources(type_code) {
                    let (resref, data, source) = match item {
                        Ok(item) => item,
                        Err(error) => {
                            trace_warn!(error = %error, "skipping unreadable module resource");
                            defects.push(ResolutionDefect {
                                resref: None,
                                resource_type: type_code,
                                tier: DefectTier::TransientModule,
                                reason: error.to_string(),
                            });
                            continue;
                        }
                    };
                    if !mode.already_reported(&seen, &resref) {
                        mode.record(&mut seen, resref);
                        callback(
                            &resref,
                            &data,
                            ResourceOrigin::Module {
                                name: name.clone(),
                                source,
                            },
                            Some(&module),
                        );
                    }
                }
            }
        }

        // Tier 5: the texture packs, in the same position the resolve path
        // checks them, so enumeration reports exactly what `resolve` returns.
        for (slot, pack) in self.texture_packs.mounted() {
            for (position, entry) in pack.entries().iter().enumerate() {
                if entry.resource_type != type_code || mode.already_reported(&seen, &entry.resref) {
                    continue;
                }
                let data = match pack.read_entry(position) {
                    Ok(data) => data,
                    Err(error) => {
                        trace_warn!(error = %error, "skipping unreadable texture pack entry");
                        defects.push(ResolutionDefect {
                            resref: Some(entry.resref),
                            resource_type: type_code,
                            tier: DefectTier::TexturePack,
                            reason: error.to_string(),
                        });
                        continue;
                    }
                };
                mode.record(&mut seen, entry.resref);
                callback(
                    &entry.resref,
                    &data,
                    ResourceOrigin::TexturePack {
                        archive: pack.name.clone(),
                        slot,
                    },
                    None,
                );
            }
        }

        // Tier 6: chitin.
        if let Some(chitin) = &self.chitin {
            let key = chitin.key();
            for entry in &key.resources {
                if entry.resource_type != type_code {
                    continue;
                }
                if mode.already_reported(&seen, &entry.resref) {
                    continue;
                }
                let bif_index = entry.resource_id.bif_index();
                let data = match chitin
                    .key_file()
                    .read_resource_by_seek(bif_index, entry.resource_id)
                {
                    Ok(d) => d,
                    Err(err) => {
                        #[cfg(feature = "tracing")]
                        tracing::debug!(
                            error = %err,
                            "chitin enumeration: BIF seek failed, skipping"
                        );
                        defects.push(ResolutionDefect {
                            resref: Some(entry.resref),
                            resource_type: type_code,
                            tier: DefectTier::Chitin,
                            reason: err.to_string(),
                        });
                        continue;
                    }
                };
                mode.record(&mut seen, entry.resref);
                callback(
                    &entry.resref,
                    &data,
                    ResourceOrigin::Chitin {
                        bif_index,
                        resource_id: entry.resource_id,
                    },
                    None,
                );
            }
        }

        Ok(defects)
    }

    /// Resolves one resource using tier precedence.
    ///
    /// Walks tiers from highest to lowest. Returns the first hit.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, resource_type = resource_type.raw_id())))]
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<GameVfsResult<'_>> {
        self.resolve_reporting(resref, resource_type).hit
    }

    /// Resolves, and reports any tier that held the resource and could not
    /// read it.
    ///
    /// [`Self::resolve`] answers `None` both for a resource nothing has and for
    /// one every holder failed to read. Those want opposite responses from a
    /// caller: the first means the install does not ship the thing, the second
    /// means it ships it and the entry is damaged. Use this where that
    /// difference matters, and [`Self::resolve`] where it does not.
    ///
    /// A defect list is not an error. The walk still falls through to lower
    /// tiers after a failure, so a `Some` hit alongside a non-empty
    /// [`Resolution::defects`] means a damaged install answered anyway.
    pub fn resolve_reporting(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Resolution<'_> {
        let mut defects = Vec::new();
        let hit = self.resolve_with_module_override(
            resref,
            resource_type,
            self.active_module.as_ref(),
            &mut defects,
        );
        Resolution { hit, defects }
    }

    /// Tier walk with a substitutable module tier.
    ///
    /// Behaves identically to [`Self::resolve`] except `module` takes
    /// the place of `self.active_module` for the duration of this
    /// call. Used by [`Self::for_each_resource_pair`] so a companion
    /// lookup against a transient module (one being enumerated under
    /// `modules/` but not currently active) sees that module's
    /// resources in the module slot.
    fn resolve_with_module_override<'a>(
        &'a self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
        module: Option<&'a CompositeModule>,
        defects: &mut Vec<ResolutionDefect>,
    ) -> Option<GameVfsResult<'a>> {
        let mut note = |tier: DefectTier, error: &dyn std::fmt::Display| {
            defects.push(ResolutionDefect {
                resref: Some(*resref),
                resource_type,
                tier,
                reason: error.to_string(),
            });
        };
        // Tier 0: the mounted save. Saved state is the player's actual world,
        // so it outranks everything the install ships.
        if let Some(save) = &self.save {
            // The loaded module's saved copies first. A save holds state for
            // every module visited, so this is scoped to the module in play:
            // serving all of them would shadow install content for modules the
            // player never loaded. The nested archive is keyed by module name
            // while the ARE and GIT inside it are named after the *area*, so
            // the archive is found by module and then probed with the caller's
            // resref rather than assuming the two agree.
            if let Some(module) = module {
                if let Ok(module_ref) = ResRef::new(module.module_root()) {
                    if let Some(nested) = save.module(&module_ref) {
                        match nested.resolve(resref, resource_type) {
                            Ok(Some(data)) => {
                                trace_debug!(
                                    source = "save_module",
                                    data_len = data.len(),
                                    "resolver hit"
                                );
                                return Some(GameVfsResult {
                                    provenance: ResolutionProvenance::Save {
                                        module: Some(module_ref),
                                    },
                                    resref: *resref,
                                    resource_type,
                                    data: Cow::Owned(data),
                                });
                            }
                            Ok(None) => {}
                            Err(error) => {
                                trace_warn!(
                                    error = %error,
                                    "saved module resource unreadable; falling through"
                                );
                                note(DefectTier::SaveModule, &error);
                            }
                        }
                    }
                }
            }

            // Then the save's flat session resources. This set is not closed:
            // both save writers sweep the whole working directory, so files
            // staged there by other engine paths ride along into the archive.
            match save.resolve(resref, resource_type) {
                Ok(Some(data)) => {
                    trace_debug!(source = "save", data_len = data.len(), "resolver hit");
                    return Some(GameVfsResult {
                        provenance: ResolutionProvenance::Save { module: None },
                        resref: *resref,
                        resource_type,
                        data: Cow::Owned(data),
                    });
                }
                Ok(None) => {}
                Err(error) => {
                    trace_warn!(error = %error, "save resource unreadable; falling through");
                    note(DefectTier::Save, &error);
                }
            }
        }

        // Tier 1: extra overrides, last-pushed wins.
        for source in self.extra_overrides.iter().rev() {
            if let Some(data) = source.resolve(resref, resource_type) {
                trace_debug!(
                    source = "extra_override",
                    data_len = data.len(),
                    "resolver hit"
                );
                return Some(GameVfsResult {
                    provenance: ResolutionProvenance::Override,
                    resref: *resref,
                    resource_type,
                    data,
                });
            }
        }

        // Tier 2: install `Override/`. Above the module because the engine
        // probes the override directory before any ERF or RIM, and a module is
        // built from exactly those. Replacing a module's file by dropping one
        // here is what the directory is for.
        if let Some(data) = self.override_dir.resolve(resref, resource_type) {
            trace_debug!(
                source = "override_dir",
                data_len = data.len(),
                "resolver hit"
            );
            return Some(GameVfsResult {
                provenance: ResolutionProvenance::Override,
                resref: *resref,
                resource_type,
                data,
            });
        }

        // Tier 3: active module (or caller-supplied stand-in).
        if let Some(module) = module {
            // A read failure here is reported and treated as a miss so the
            // lower tiers still get their turn, matching how the chitin tier
            // already handles unreadable entries.
            match module.resolve(resref, resource_type) {
                Ok(Some(found)) => {
                    trace_debug!(
                        source = ?found.source,
                        data_len = found.data.len(),
                        "resolver hit"
                    );
                    return Some(GameVfsResult {
                        provenance: ResolutionProvenance::Composite(found.source),
                        resref: found.resref,
                        resource_type: found.resource_type,
                        data: Cow::Owned(found.data),
                    });
                }
                Ok(None) => {}
                Err(error) => {
                    trace_warn!(error = %error, "module resource unreadable; falling through");
                    note(DefectTier::Module, &error);
                }
            }
        }

        // Tier 4: the texture packs. Below the module archives and above the
        // base resources, which is where the engine's key-table walk puts its
        // second tagged ERF class. Our tier model is coarser than the engine's
        // here: it distinguishes ERF, RIM and ERF again where we have `Module`
        // and `Chitin`, so this is placed relative to what we have rather than
        // matching that walk step for step.
        if let Some(hit) = self.texture_packs.resolve(resref, resource_type) {
            let slot = hit.slot;
            match hit.bytes {
                Ok(data) => {
                    // The slot rather than the archive name, which is only
                    // reachable through the pack and would go unused without
                    // the tracing feature. `texture_packs()` maps one to the
                    // other for anyone who wants the name.
                    trace_debug!(
                        source = "texture_pack",
                        slot = ?slot,
                        data_len = data.len(),
                        "resolver hit"
                    );
                    return Some(GameVfsResult {
                        provenance: ResolutionProvenance::TexturePack(slot),
                        resref: *resref,
                        resource_type,
                        data: Cow::Owned(data),
                    });
                }
                Err(error) => {
                    trace_warn!(error = %error, "texture pack entry unreadable; falling through");
                    note(DefectTier::TexturePack, &error);
                }
            }
        }

        // Tier 5: chitin.key / BIFs (seek-based).
        if let Some(chitin) = &self.chitin {
            let key_file = chitin.key_file();
            if let Some(entry) = key_file.resource_entry(resref, resource_type) {
                let bif_index = entry.resource_id.bif_index();
                let resource_id = entry.resource_id;
                match key_file.read_resource_by_seek(bif_index, resource_id) {
                    Ok(data) => {
                        trace_debug!(
                            source = "chitin",
                            bif_index,
                            resource_id = resource_id.raw(),
                            data_len = data.len(),
                            "resolver hit"
                        );
                        return Some(GameVfsResult {
                            provenance: ResolutionProvenance::KeyBif {
                                bif_index,
                                resource_id,
                            },
                            resref: *resref,
                            resource_type,
                            data: Cow::Owned(data),
                        });
                    }
                    Err(err) => {
                        #[cfg(feature = "tracing")]
                        tracing::debug!(
                            error = %err,
                            "chitin BIF seek read failed, treating as miss"
                        );
                        // The key table named this resource, so it exists and
                        // the read is what failed. Discarding that leaves the
                        // caller with the same answer as a resref no archive
                        // has ever heard of.
                        note(DefectTier::Chitin, &err);
                    }
                }
            }
        }

        trace_debug!("resolver miss");
        None
    }

    /// Resolves one texture resource and optional `TXI` sidecar.
    ///
    /// Resolution behavior:
    /// 1. Resolve the texture using normal source precedence.
    /// 2. Resolve `TXI` with the same `resref` using independent global source
    ///    precedence (not bound to the texture's winning source).
    ///
    /// If texture resolution fails, returns `None` even if a `TXI` exists.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, texture_type = texture_type.raw_id())))]
    pub fn resolve_texture_with_txi(
        &self,
        resref: &ResRef,
        texture_type: ResourceTypeCode,
    ) -> Option<TextureWithTxiResult<'_>> {
        let texture = self.resolve(resref, texture_type)?;
        let txi_type = ResourceTypeCode::from(ResourceType::Txi);
        let txi = self.resolve(resref, txi_type);
        trace_debug!(
            texture_source = ?texture.provenance,
            txi_resolved = txi.is_some(),
            "texture+txi resolution complete"
        );
        Some(TextureWithTxiResult { texture, txi })
    }

    /// Resolves one resource from raw query values.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::InvalidResRef`] when `resref` is not a valid one. A
    /// resref that is valid and resolves to nothing is `Ok(None)`, so the
    /// error says the query was malformed rather than that the miss failed.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref, resource_type = resource_type_id)))]
    #[doc(hidden)]
    pub fn resolve_raw(
        &self,
        resref: &str,
        resource_type_id: u16,
    ) -> Result<Option<GameVfsResult<'_>>, GameVfsError> {
        let resref = ResRef::new(resref).map_err(|source| GameVfsError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        Ok(self.resolve(&resref, ResourceTypeCode::from_raw_id(resource_type_id)))
    }

    /// Resolves one texture and optional `TXI` sidecar from raw query values.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::InvalidResRef`] when `resref` is not a valid one. A
    /// texture that resolves to nothing is `Ok(None)`.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref, texture_type = texture_type_id)))]
    pub fn resolve_texture_with_txi_raw(
        &self,
        resref: &str,
        texture_type_id: u16,
    ) -> Result<Option<TextureWithTxiResult<'_>>, GameVfsError> {
        let resref = ResRef::new(resref).map_err(|source| GameVfsError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        Ok(self.resolve_texture_with_txi(&resref, ResourceTypeCode::from_raw_id(texture_type_id)))
    }

    /// Resolves one `TPC` resource, parses it, and returns handoff-ready
    /// container parts plus an optional external `TXI` sidecar.
    ///
    /// # Errors
    ///
    /// [`TpcHandoffError::ParseTpc`] when the resource resolves and its bytes
    /// are not a readable TPC. A miss is `Ok(None)`, so the error always means
    /// a file that is there and wrong.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref)))]
    pub fn resolve_tpc_with_txi_handoff(
        &self,
        resref: &ResRef,
    ) -> Result<Option<TpcWithTxiHandoffResult<'_>>, TpcHandoffError> {
        let resolved = match self
            .resolve_texture_with_txi(resref, ResourceTypeCode::from(ResourceType::Tpc))
        {
            Some(resolved) => resolved,
            None => {
                trace_debug!("tpc handoff miss");
                return Ok(None);
            }
        };
        let tpc = read_tpc_from_bytes(&resolved.texture.data)
            .map_err(|source| TpcHandoffError::ParseTpc { source })?;
        trace_debug!(
            payload_len = tpc.payload.len(),
            txi_footer_len = tpc.txi_footer.len(),
            "tpc handoff parse complete"
        );
        Ok(Some(TpcWithTxiHandoffResult { resolved, tpc }))
    }

    /// Resolves one `TPC` resource and optional `TXI` sidecar from a raw query
    /// `resref`, returning parsed handoff-ready container parts.
    ///
    /// # Errors
    ///
    /// [`TpcHandoffError::InvalidResRef`] when `resref` is not a valid one,
    /// and [`TpcHandoffError::ParseTpc`] on the terms
    /// [`Self::resolve_tpc_with_txi_handoff`] gives.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref)))]
    pub fn resolve_tpc_with_txi_handoff_raw(
        &self,
        resref: &str,
    ) -> Result<Option<TpcWithTxiHandoffResult<'_>>, TpcHandoffError> {
        let resref = ResRef::new(resref).map_err(|source| TpcHandoffError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        self.resolve_tpc_with_txi_handoff(&resref)
    }

    /// Resolves one MDL model resource and optional MDX vertex data companion.
    ///
    /// Resolution behavior:
    /// 1. Resolve the MDL using normal source precedence.
    /// 2. Resolve MDX with the same `resref` using independent global source
    ///    precedence (not bound to the MDL's winning source).
    ///
    /// If MDL resolution fails, returns `None` even if an MDX exists.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref)))]
    pub fn resolve_mdl_with_mdx(&self, resref: &ResRef) -> Option<MdlWithMdxResult<'_>> {
        let mdl = self.resolve(resref, ResourceTypeCode::from(ResourceType::Mdl))?;
        let mdx_type = ResourceTypeCode::from(ResourceType::Mdx);
        let mdx = self.resolve(resref, mdx_type);
        trace_debug!(
            mdl_source = ?mdl.provenance,
            mdx_resolved = mdx.is_some(),
            "mdl+mdx resolution complete"
        );
        Some(MdlWithMdxResult { mdl, mdx })
    }

    /// Resolves one MDL model and optional MDX companion from raw query values.
    ///
    /// # Errors
    ///
    /// [`GameVfsError::InvalidResRef`] when `resref` is not a valid one. An
    /// MDL that resolves to nothing is `Ok(None)`, MDX or no MDX.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref)))]
    pub fn resolve_mdl_with_mdx_raw(
        &self,
        resref: &str,
    ) -> Result<Option<MdlWithMdxResult<'_>>, GameVfsError> {
        let resref = ResRef::new(resref).map_err(|source| GameVfsError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        Ok(self.resolve_mdl_with_mdx(&resref))
    }

    /// Resolves one MDL model resource, parses it (with MDX vertex data if
    /// available), and returns a handoff-ready parsed model.
    ///
    /// # Errors
    ///
    /// [`MdlHandoffError::ParseMdl`] when the MDL resolves and will not parse.
    /// An absent MDX is not an error: the model is read without vertex data.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref)))]
    pub fn resolve_mdl_with_mdx_handoff(
        &self,
        resref: &ResRef,
    ) -> Result<Option<MdlWithMdxHandoffResult<'_>>, MdlHandoffError> {
        let resolved = match self.resolve_mdl_with_mdx(resref) {
            Some(resolved) => resolved,
            None => {
                trace_debug!("mdl handoff miss");
                return Ok(None);
            }
        };
        let mdx_data = resolved.mdx.as_ref().map(|r| r.data.as_ref());
        let model = read_mdl_from_bytes(&resolved.mdl.data, mdx_data)
            .map_err(|source| MdlHandoffError::ParseMdl { source })?;
        trace_debug!(
            node_count = model.node_count,
            root_name = model.root_node.name.as_str(),
            has_mdx = mdx_data.is_some(),
            "mdl handoff parse complete"
        );
        Ok(Some(MdlWithMdxHandoffResult { resolved, model }))
    }

    /// Resolves one MDL model and optional MDX companion from a raw query
    /// `resref`, returning a parsed handoff-ready model.
    ///
    /// # Errors
    ///
    /// [`MdlHandoffError::InvalidResRef`] when `resref` is not a valid one,
    /// and [`MdlHandoffError::ParseMdl`] on the terms
    /// [`Self::resolve_mdl_with_mdx_handoff`] gives.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref)))]
    pub fn resolve_mdl_with_mdx_handoff_raw(
        &self,
        resref: &str,
    ) -> Result<Option<MdlWithMdxHandoffResult<'_>>, MdlHandoffError> {
        let resref = ResRef::new(resref).map_err(|source| MdlHandoffError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        self.resolve_mdl_with_mdx_handoff(&resref)
    }
}

/// Errors produced by GameVfs setup/query operations.
#[derive(Debug, Error)]
pub enum GameVfsError {
    /// Query/entry resref failed validation.
    #[error("invalid resref `{value}`: {source}")]
    InvalidResRef {
        /// Original invalid value.
        value: String,
        /// Validation details.
        #[source]
        source: ResRefError,
    },
    /// Filesystem error while walking a directory.
    #[error("filesystem error at `{}`: {source}", path.display())]
    Io {
        /// Path that triggered the error.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Loading `chitin.key` from the game root failed.
    #[error("chitin.key load failed: {0}")]
    ChitinLoad(#[from] ChitinError),
    /// Module load failure not covered by [`Self::ModuleNotFound`]
    /// (e.g. one of the module's archive files exists but failed
    /// to parse).
    #[error("module load failed: {0}")]
    Module(#[from] CompositeModuleError),
    /// `load_module` was called against a `GameVfs` that has no
    /// game root (built via [`GameVfs::new`] rather than
    /// [`GameVfs::from_game_root`]).
    #[error("cannot load module: GameVfs was not built from a game root")]
    NoGameRoot,
    /// No module source files exist for the requested name under
    /// `<game_root>/modules/`.
    #[error("module `{name}` has no source files under modules/")]
    ModuleNotFound {
        /// Requested module name.
        name: String,
    },
    /// The save archive could not be opened or indexed.
    #[error("failed to mount save archive `{}`: {source}", path.display())]
    SaveMount {
        /// Archive path that failed to mount.
        path: PathBuf,
        /// Underlying archive error.
        #[source]
        source: ErfBinaryError,
    },
}

/// Errors produced by TPC handoff helper operations.
#[derive(Debug, Error)]
pub enum TpcHandoffError {
    /// Query `resref` failed validation.
    #[error("invalid resref `{value}`: {source}")]
    InvalidResRef {
        /// Original invalid value.
        value: String,
        /// Validation details.
        #[source]
        source: ResRefError,
    },
    /// TPC container parsing failed after resource resolution.
    #[error("failed to parse resolved TPC: {source}")]
    ParseTpc {
        /// Underlying TPC parse/validation error.
        #[source]
        source: TpcBinaryError,
    },
}

/// Errors produced by MDL handoff helper operations.
#[derive(Debug, Error)]
pub enum MdlHandoffError {
    /// Query `resref` failed validation.
    #[error("invalid resref `{value}`: {source}")]
    InvalidResRef {
        /// Original invalid value.
        value: String,
        /// Validation details.
        #[source]
        source: ResRefError,
    },
    /// MDL parsing failed after resource resolution.
    #[error("failed to parse resolved MDL: {source}")]
    ParseMdl {
        /// Underlying MDL parse error.
        #[source]
        source: MdlError,
    },
}

fn classify_tpc_embedded_payload(payload: &[u8]) -> TpcEmbeddedPayloadHint {
    if payload.starts_with(b"DDS ") && read_dds_from_bytes(payload).is_ok() {
        return TpcEmbeddedPayloadHint::DdsByMagic;
    }
    if read_tga_from_bytes(payload).is_ok() {
        return TpcEmbeddedPayloadHint::LikelyTga;
    }
    TpcEmbeddedPayloadHint::Unknown
}

#[cfg(test)]
mod tests {
    use rakata_core::ResRef;
    use rakata_core::{ResourceType, ResourceTypeCode};

    use super::OverridePayload;
    use super::{
        classify_tpc_embedded_payload, GameVfs, GameVfsError, OverrideInput, OverrideSource,
        TpcEmbeddedPayloadHint, TpcHandoffError,
    };

    fn sample_tpc_bytes(payload: &[u8], txi_footer: &[u8]) -> Vec<u8> {
        let header = rakata_formats::TpcHeader {
            data_size: 0,
            alpha_test: 0.5,
            width: 2,
            height: 2,
            pixel_type: 4,
            mipmap_count: 1,
            reserved: [0_u8; 114],
        };
        let tpc = rakata_formats::Tpc::new(header, payload.to_vec(), txi_footer.to_vec());
        rakata_formats::write_tpc_to_vec(&tpc).expect("tpc bytes")
    }

    fn sample_tpc_bytes_exact_payload(payload: &[u8]) -> Vec<u8> {
        let width = u16::try_from(payload.len()).expect("payload len fits u16");
        let header = rakata_formats::TpcHeader {
            data_size: 0,
            alpha_test: 0.0,
            width,
            height: 1,
            pixel_type: 1,
            mipmap_count: 1,
            reserved: [0_u8; 114],
        };
        let tpc = rakata_formats::Tpc::new(header, payload.to_vec(), Vec::new());
        rakata_formats::write_tpc_to_vec(&tpc).expect("tpc bytes")
    }

    fn sample_dds_bytes() -> Vec<u8> {
        let mut dds = rakata_formats::Dds::new_d3d(rakata_formats::DdsNewD3dParams {
            height: 4,
            width: 4,
            depth: None,
            format: rakata_formats::DdsD3dFormat::DXT1,
            mipmap_levels: Some(1),
            caps2: None,
        })
        .expect("valid dds");
        dds.data.fill(0x11);
        rakata_formats::write_dds_to_vec(&dds).expect("dds bytes")
    }

    fn sample_tga_bytes() -> Vec<u8> {
        let tga =
            rakata_formats::Tga::new_rgba(1, 1, vec![0x11, 0x22, 0x33, 0x44]).expect("valid tga");
        rakata_formats::write_tga_to_vec(&tga).expect("tga bytes")
    }

    #[test]
    fn resolver_raw_query_validates_resref() {
        let resolver = GameVfs::new();
        // Characters with no Windows-1252 mapping (CJK, emoji) are
        // the only resref inputs the validator still rejects post
        // engine audit. See resref.rs for the full rule set.
        let err = resolver
            .resolve_raw("名前", ResourceType::Dlg.type_id())
            .expect_err("invalid resref should fail");
        assert!(matches!(err, GameVfsError::InvalidResRef { .. }));
    }

    #[test]
    fn override_lookup_is_case_insensitive() {
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "MoDuLe".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Dlg),
            payload: OverridePayload::Bytes(b"override".to_vec()),
            source_label: "override/Module.dlg".into(),
        }])
        .expect("override source");
        let resolver = GameVfs::new().with_override(override_source);

        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(&*resolved.data, b"override");
    }

    #[test]
    fn override_collisions_are_deterministic_from_unsorted_inputs() {
        let source = OverrideSource::from_inputs(vec![
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Dlg),
                payload: OverridePayload::Bytes(b"late".to_vec()),
                source_label: "z_override/module.dlg".into(),
            },
            OverrideInput {
                resref: "MoDuLe".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Dlg),
                payload: OverridePayload::Bytes(b"early".to_vec()),
                source_label: "a_override/MODULE.dlg".into(),
            },
        ])
        .expect("override source");

        assert_eq!(source.collisions().len(), 1);

        let resolver = GameVfs::new().with_override(source);
        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(&*resolved.data, b"early");
    }

    #[test]
    fn texture_with_txi_returns_none_when_texture_is_missing() {
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            payload: OverridePayload::Bytes(b"mipmap 0".to_vec()),
            source_label: "override/module.txi".into(),
        }])
        .expect("override source");
        let resolver = GameVfs::new().with_override(override_source);

        let resref = ResRef::new("module").expect("resref");
        assert!(resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .is_none());
    }

    #[test]
    fn texture_with_txi_is_case_insensitive_for_pairing() {
        let override_source = OverrideSource::from_inputs(vec![
            OverrideInput {
                resref: "MoDuLe".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Tpc),
                payload: OverridePayload::Bytes(b"texture".to_vec()),
                source_label: "override/module.tpc".into(),
            },
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Txi),
                payload: OverridePayload::Bytes(b"mipmap 0".to_vec()),
                source_label: "override/module.txi".into(),
            },
        ])
        .expect("override source");
        let resolver = GameVfs::new().with_override(override_source);

        let resref = ResRef::new("MODULE").expect("resref");
        let resolved = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .expect("must resolve");
        assert_eq!(&*resolved.texture.data, b"texture");
        assert_eq!(&*resolved.txi.expect("txi").data, b"mipmap 0");
    }

    #[test]
    fn texture_with_txi_uses_independent_tier_walk_per_resource() {
        // Lower tier holds the texture + a stale TXI. A higher
        // extra-override layer holds only the TXI replacement. The
        // texture wins from the lower tier; the TXI lookup happens
        // independently and finds the higher-tier override.
        let lower = OverrideSource::from_inputs(vec![
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Tpc),
                payload: OverridePayload::Bytes(b"lower-texture".to_vec()),
                source_label: "lower/module.tpc".into(),
            },
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Txi),
                payload: OverridePayload::Bytes(b"lower-txi".to_vec()),
                source_label: "lower/module.txi".into(),
            },
        ])
        .expect("lower override source");
        let higher = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            payload: OverridePayload::Bytes(b"higher-txi".to_vec()),
            source_label: "higher/module.txi".into(),
        }])
        .expect("higher override source");

        let resolver = GameVfs::new().with_override(lower).with_override(higher);

        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .expect("must resolve");
        assert_eq!(&*resolved.texture.data, b"lower-texture");
        let txi = resolved.txi.expect("txi");
        assert_eq!(&*txi.data, b"higher-txi");
    }

    #[test]
    fn resolution_collapses_a_shadowed_resref_and_the_survey_keeps_both() {
        // The whole point of the second contract. Two override tiers hold the
        // same resref; resolution reports the winner once, a survey reports
        // both copies. Getting this backwards is how ~106 module.ifo files
        // became one row in an inventory.
        let lower = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Ifo),
            payload: OverridePayload::Bytes(b"lower-ifo".to_vec()),
            source_label: "lower/module.ifo".into(),
        }])
        .expect("lower override source");
        let higher = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Ifo),
            payload: OverridePayload::Bytes(b"higher-ifo".to_vec()),
            source_label: "higher/module.ifo".into(),
        }])
        .expect("higher override source");

        let resolver = GameVfs::new().with_override(lower).with_override(higher);

        let mut resolved = Vec::new();
        resolver
            .for_each_resource(ResourceType::Ifo, |_resref, data, _origin| {
                resolved.push(data.to_vec());
            })
            .expect("enumeration succeeds");
        assert_eq!(
            resolved,
            vec![b"higher-ifo".to_vec()],
            "resolution reports the winning copy only"
        );

        let mut copies = Vec::new();
        resolver
            .for_each_resource_copy(ResourceType::Ifo, |_resref, data, _origin| {
                copies.push(data.to_vec());
            })
            .expect("enumeration succeeds");
        assert_eq!(
            copies,
            vec![b"higher-ifo".to_vec(), b"lower-ifo".to_vec()],
            "the survey reports every copy, highest tier first"
        );
    }

    #[test]
    fn texture_with_txi_supports_tpc_tga_and_dds_queries() {
        let mut inputs = Vec::new();
        for (label, ty) in [
            ("tpc", ResourceType::Tpc),
            ("tga", ResourceType::Tga),
            ("dds", ResourceType::Dds),
        ] {
            inputs.push(OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ty),
                payload: OverridePayload::Bytes(label.as_bytes().to_vec()),
                source_label: format!("override/module.{label}"),
            });
        }
        inputs.push(OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            payload: OverridePayload::Bytes(b"mipmap 0".to_vec()),
            source_label: "override/module.txi".into(),
        });

        let override_source = OverrideSource::from_inputs(inputs).expect("override");
        let resolver = GameVfs::new().with_override(override_source);
        let resref = ResRef::new("module").expect("resref");

        let resolved_tpc = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .expect("tpc");
        assert_eq!(&*resolved_tpc.texture.data, b"tpc");
        assert_eq!(&*resolved_tpc.txi.expect("txi").data, b"mipmap 0");

        let resolved_tga = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tga))
            .expect("tga");
        assert_eq!(&*resolved_tga.texture.data, b"tga");
        assert_eq!(&*resolved_tga.txi.expect("txi").data, b"mipmap 0");

        let resolved_dds = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Dds))
            .expect("dds");
        assert_eq!(&*resolved_dds.texture.data, b"dds");
        assert_eq!(&*resolved_dds.txi.expect("txi").data, b"mipmap 0");
    }

    #[test]
    fn tpc_handoff_parses_container_and_preserves_boundaries() {
        let payload = vec![0xAA; 16];
        let embedded_txi = b"cube 1\n".to_vec();
        let tpc_bytes = sample_tpc_bytes(&payload, &embedded_txi);

        let override_source = OverrideSource::from_inputs(vec![
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Tpc),
                payload: OverridePayload::Bytes(tpc_bytes.clone()),
                source_label: "override/module.tpc".into(),
            },
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Txi),
                payload: OverridePayload::Bytes(b"external 1".to_vec()),
                source_label: "override/module.txi".into(),
            },
        ])
        .expect("override source");
        let resolver = GameVfs::new().with_override(override_source);

        let resref = ResRef::new("module").expect("resref");
        let handoff = resolver
            .resolve_tpc_with_txi_handoff(&resref)
            .expect("handoff parse")
            .expect("resolved");
        assert_eq!(&*handoff.resolved.texture.data, &*tpc_bytes);
        assert_eq!(handoff.tpc.payload, payload);
        assert_eq!(handoff.tpc.txi_footer, embedded_txi);
        assert_eq!(&*handoff.resolved.txi.expect("txi").data, b"external 1");
    }

    #[test]
    fn tpc_handoff_reports_parse_errors_for_invalid_tpc_data() {
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Tpc),
            payload: OverridePayload::Bytes(b"bad".to_vec()),
            source_label: "override/module.tpc".into(),
        }])
        .expect("override source");
        let resolver = GameVfs::new().with_override(override_source);
        let resref = ResRef::new("module").expect("resref");

        let err = resolver
            .resolve_tpc_with_txi_handoff(&resref)
            .expect_err("invalid tpc should fail");
        assert!(matches!(err, TpcHandoffError::ParseTpc { .. }));
    }

    #[test]
    fn tpc_handoff_exposes_embedded_payload_hint() {
        let payload = sample_dds_bytes();
        let tpc_bytes = sample_tpc_bytes_exact_payload(&payload);

        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Tpc),
            payload: OverridePayload::Bytes(tpc_bytes),
            source_label: "override/module.tpc".into(),
        }])
        .expect("override source");
        let resolver = GameVfs::new().with_override(override_source);
        let resref = ResRef::new("module").expect("resref");

        let handoff = resolver
            .resolve_tpc_with_txi_handoff(&resref)
            .expect("handoff parse")
            .expect("resolved");
        assert_eq!(
            handoff.embedded_payload_hint(),
            TpcEmbeddedPayloadHint::DdsByMagic
        );
    }

    #[test]
    fn tpc_handoff_raw_query_validates_resref() {
        let resolver = GameVfs::new();
        // Characters with no Windows-1252 mapping (CJK, emoji) are
        // the only resref inputs the validator still rejects post
        // engine audit. See resref.rs for the full rule set.
        let err = resolver
            .resolve_tpc_with_txi_handoff_raw("名前")
            .expect_err("invalid resref should fail");
        assert!(matches!(err, TpcHandoffError::InvalidResRef { .. }));
    }

    #[test]
    fn tpc_embedded_payload_hint_detects_dds_magic() {
        let payload = sample_dds_bytes();
        assert_eq!(
            classify_tpc_embedded_payload(payload.as_slice()),
            TpcEmbeddedPayloadHint::DdsByMagic
        );
    }

    #[test]
    fn tpc_embedded_payload_hint_detects_likely_tga() {
        let payload = sample_tga_bytes();
        assert_eq!(
            classify_tpc_embedded_payload(payload.as_slice()),
            TpcEmbeddedPayloadHint::LikelyTga
        );
    }

    #[test]
    fn tpc_embedded_payload_hint_is_unknown_when_no_signature_matches() {
        let payload = [0xFF_u8; 12];
        assert_eq!(
            classify_tpc_embedded_payload(&payload),
            TpcEmbeddedPayloadHint::Unknown
        );
    }

    #[test]
    fn tpc_embedded_payload_hint_requires_valid_dds_parse() {
        let payload = b"DDS not-a-valid-dds-container";
        assert_eq!(
            classify_tpc_embedded_payload(payload),
            TpcEmbeddedPayloadHint::Unknown
        );
    }

    // -- OverrideSource::load_from_directory --

    mod load_from_directory_tests {
        use super::super::OverrideSource;

        use std::fs;

        use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
        use tempfile::TempDir;

        #[test]
        fn missing_directory_returns_empty_source() {
            let temp = TempDir::new().expect("create tempdir");
            let missing = temp.path().join("Override");

            let source = OverrideSource::load_from_directory(&missing)
                .expect("missing directory is not an error");
            assert_eq!(source.len(), 0);
        }

        #[test]
        fn empty_directory_returns_empty_source() {
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("Override");
            fs::create_dir(&override_dir).expect("create override dir");

            let source = OverrideSource::load_from_directory(&override_dir)
                .expect("empty directory is not an error");
            assert_eq!(source.len(), 0);
        }

        #[test]
        fn directory_name_is_matched_case_insensitively() {
            // On-disk: `override/`. Caller asks for `Override/`.
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("override");
            fs::create_dir(&override_dir).expect("create override dir");
            fs::write(override_dir.join("g_w_blstr.uti"), b"item bytes").expect("write fixture");

            let asked = temp.path().join("Override");
            let source = OverrideSource::load_from_directory(&asked)
                .expect("case-insensitive directory lookup must succeed");
            assert_eq!(source.len(), 1);
            let resref = ResRef::new("g_w_blstr").expect("valid resref");
            assert_eq!(
                source
                    .resolve(&resref, ResourceTypeCode::from(ResourceType::Uti))
                    .expect("must resolve")
                    .as_ref(),
                b"item bytes",
            );
        }

        #[test]
        fn classifies_files_by_extension_case_insensitively() {
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("Override");
            fs::create_dir(&override_dir).expect("create override dir");
            fs::write(override_dir.join("g_w_blstr.UTI"), b"upper ext")
                .expect("write upper-cased extension");
            fs::write(override_dir.join("p_bastila.utc"), b"creature bytes")
                .expect("write lower-cased extension");

            let source =
                OverrideSource::load_from_directory(&override_dir).expect("load must succeed");
            assert_eq!(source.len(), 2);

            let blaster = ResRef::new("g_w_blstr").expect("valid resref");
            assert_eq!(
                source
                    .resolve(&blaster, ResourceTypeCode::from(ResourceType::Uti))
                    .expect("uti resolves")
                    .as_ref(),
                b"upper ext",
            );
            let bastila = ResRef::new("p_bastila").expect("valid resref");
            assert_eq!(
                source
                    .resolve(&bastila, ResourceTypeCode::from(ResourceType::Utc))
                    .expect("utc resolves")
                    .as_ref(),
                b"creature bytes",
            );
        }

        #[test]
        fn skips_files_with_unknown_extensions() {
            // Engine ignores files with extensions not in its
            // resource-type table (e.g. notes.txt, .log, .bak).
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("Override");
            fs::create_dir(&override_dir).expect("create override dir");
            fs::write(override_dir.join("notes.txt"), b"random notes").expect("write fixture");
            fs::write(override_dir.join("mod_backup.bak"), b"backup").expect("write fixture");
            fs::write(override_dir.join("g_w_blstr.uti"), b"real item").expect("write fixture");

            let source =
                OverrideSource::load_from_directory(&override_dir).expect("load must succeed");
            assert_eq!(source.len(), 1);
            let resref = ResRef::new("g_w_blstr").expect("valid resref");
            assert!(source
                .resolve(&resref, ResourceTypeCode::from(ResourceType::Uti))
                .is_some());
        }

        #[test]
        fn skips_files_whose_basename_is_not_a_valid_resref() {
            // Engine's resref validator rejects strings outside the
            // Windows-1252 encodable range. The loader skips silently.
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("Override");
            fs::create_dir(&override_dir).expect("create override dir");
            // CJK basename: not Windows-1252 encodable -> rejected.
            fs::write(override_dir.join("名前.uti"), b"bad name").expect("write fixture");
            fs::write(override_dir.join("g_w_blstr.uti"), b"good name").expect("write fixture");

            let source =
                OverrideSource::load_from_directory(&override_dir).expect("load must succeed");
            assert_eq!(source.len(), 1);
        }

        #[test]
        fn skips_subdirectories() {
            // Engine reads only the top level of Override/;
            // subdirectory contents are ignored even if they contain
            // valid resource files.
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("Override");
            fs::create_dir(&override_dir).expect("create override dir");
            let nested = override_dir.join("MyMod");
            fs::create_dir(&nested).expect("create nested dir");
            fs::write(nested.join("g_w_blstr.uti"), b"nested item")
                .expect("write fixture in subdir");
            fs::write(override_dir.join("p_bastila.utc"), b"top-level creature")
                .expect("write fixture at top");

            let source =
                OverrideSource::load_from_directory(&override_dir).expect("load must succeed");
            assert_eq!(source.len(), 1);
            let bastila = ResRef::new("p_bastila").expect("valid resref");
            assert!(source
                .resolve(&bastila, ResourceTypeCode::from(ResourceType::Utc))
                .is_some());
            let blaster = ResRef::new("g_w_blstr").expect("valid resref");
            assert!(source
                .resolve(&blaster, ResourceTypeCode::from(ResourceType::Uti))
                .is_none());
        }
    }

    /// The save tier against a real fixture save.
    ///
    /// `000007 - Game6` holds saved state for exactly one module,
    /// `tar_m02af`, whose nested archive carries an `ARE` and a `GIT` named
    /// after the *area* (`m02af`) plus a `Module` `IFO`. The tests below pair
    /// it with a synthetic install module of the same name so the saved
    /// copies have static counterparts to shadow.
    mod save_tier {
        use std::fs;

        use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
        use tempfile::TempDir;

        use crate::game_vfs::{GameVfs, ResolutionProvenance, ResourceOrigin};

        const SAVE: &str = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/saves/000007 - Game6/SAVEGAME.sav"
        );
        const MODULE: &str = "tar_m02af";
        const AREA: &str = "m02af";

        const STATIC_GIT: &[u8] = b"static git from the install";
        const STATIC_ARE: &[u8] = b"static are from the install";
        const STATIC_DLG: &[u8] = b"static dialogue from the install";

        fn resref(value: &str) -> ResRef {
            ResRef::new(value).expect("test resref is valid")
        }

        fn code(kind: ResourceType) -> ResourceTypeCode {
            ResourceTypeCode::from(kind)
        }

        /// Builds an install module carrying static versions of the two
        /// resources the save also stores, plus one the save does not.
        fn install_module() -> TempDir {
            let dir = tempfile::tempdir().expect("temp dir");
            let mut rim = rakata_formats::Rim::new();
            rim.push_resource(resref(AREA), code(ResourceType::Git), STATIC_GIT.to_vec());
            rim.push_resource(resref(AREA), code(ResourceType::Are), STATIC_ARE.to_vec());
            rim.push_resource(
                resref("greeting"),
                code(ResourceType::Dlg),
                STATIC_DLG.to_vec(),
            );
            let bytes = rakata_formats::write_rim_to_vec(&rim).expect("rim bytes");
            fs::write(dir.path().join(format!("{MODULE}.rim")), bytes).expect("write module rim");
            dir
        }

        fn mounted() -> (GameVfs, TempDir) {
            let dir = install_module();
            let mut vfs = GameVfs::new();
            vfs.mount_save(SAVE).expect("fixture save mounts");
            vfs.load_module_at(dir.path(), MODULE)
                .expect("synthetic module loads");
            (vfs, dir)
        }

        #[test]
        fn mounting_a_save_does_not_load_a_module() {
            let mut vfs = GameVfs::new();
            vfs.mount_save(SAVE).expect("fixture save mounts");

            assert!(vfs.active_module().is_none());
            assert_eq!(
                vfs.mounted_save().expect("save is mounted").module_count(),
                1
            );
        }

        #[test]
        fn saved_module_state_shadows_the_installs_static_copies() {
            let (vfs, _dir) = mounted();

            for kind in [ResourceType::Git, ResourceType::Are] {
                let hit = vfs
                    .resolve(&resref(AREA), code(kind))
                    .unwrap_or_else(|| panic!("{kind:?} resolves"));

                assert_eq!(
                    hit.provenance,
                    ResolutionProvenance::Save {
                        module: Some(resref(MODULE))
                    },
                    "{kind:?} should come from the save"
                );
                assert_ne!(
                    hit.data.as_ref(),
                    STATIC_GIT,
                    "{kind:?} should not be the install's copy"
                );
                assert_ne!(hit.data.as_ref(), STATIC_ARE);
            }
        }

        #[test]
        fn the_saved_module_info_shadows_by_its_own_resref() {
            // The IFO is stored as `Module` inside the nested archive rather
            // than under the area name the ARE and GIT use.
            let (vfs, _dir) = mounted();

            let hit = vfs
                .resolve(&resref("module"), code(ResourceType::Ifo))
                .expect("saved module info resolves");

            assert!(hit.provenance.is_save());
        }

        #[test]
        fn module_resources_the_save_does_not_store_fall_through() {
            let (vfs, _dir) = mounted();

            let hit = vfs
                .resolve(&resref("greeting"), code(ResourceType::Dlg))
                .expect("dialogue resolves");

            assert_eq!(hit.data.as_ref(), STATIC_DLG);
            assert!(
                !hit.provenance.is_save(),
                "a save stores no dialogue, so this must come from the module"
            );
        }

        #[test]
        fn flat_session_resources_resolve_without_a_loaded_module() {
            let mut vfs = GameVfs::new();
            vfs.mount_save(SAVE).expect("fixture save mounts");

            let hit = vfs
                .resolve(&resref("repute"), code(ResourceType::Fac))
                .expect("faction table resolves");

            assert_eq!(hit.provenance, ResolutionProvenance::Save { module: None });
            assert!(!hit.data.is_empty());
        }

        #[test]
        fn saved_module_state_stays_hidden_until_its_module_is_loaded() {
            let mut vfs = GameVfs::new();
            vfs.mount_save(SAVE).expect("fixture save mounts");

            // A save holds state for every module visited. Serving it without
            // the module loaded would shadow install content for modules the
            // player never entered.
            assert!(vfs
                .resolve(&resref(AREA), code(ResourceType::Git))
                .is_none());
        }

        #[test]
        fn unmounting_restores_the_installs_copies_and_keeps_the_module() {
            let (mut vfs, _dir) = mounted();

            vfs.unmount_save();

            let hit = vfs
                .resolve(&resref(AREA), code(ResourceType::Git))
                .expect("static git resolves again");
            assert_eq!(hit.data.as_ref(), STATIC_GIT);
            assert!(vfs.mounted_save().is_none());
            assert_eq!(vfs.active_module(), Some(MODULE));
        }

        #[test]
        fn unloading_the_module_leaves_the_save_mounted() {
            let (mut vfs, _dir) = mounted();

            vfs.unload_module();

            assert!(vfs.mounted_save().is_some());
            assert!(vfs
                .resolve(&resref("repute"), code(ResourceType::Fac))
                .is_some_and(|hit| hit.provenance.is_save()));
            // With no module loaded the saved module state goes out of scope
            // again, and the install module is gone with it.
            assert!(vfs
                .resolve(&resref(AREA), code(ResourceType::Git))
                .is_none());
        }

        #[test]
        fn mounting_a_second_save_replaces_the_first() {
            let mut vfs = GameVfs::new();
            vfs.mount_save(SAVE).expect("first mount");
            vfs.mount_save(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fixtures/saves/000000 - QUICKSAVE/SAVEGAME.sav"
            ))
            .expect("second mount");

            assert_eq!(
                vfs.mounted_save().expect("save is mounted").module_count(),
                4
            );
        }

        /// Collects one enumeration pass into `(resref, origin)` pairs.
        fn enumerate(vfs: &GameVfs, kind: ResourceType) -> Vec<(String, ResourceOrigin)> {
            let mut seen = Vec::new();
            vfs.for_each_resource(kind, |resref, _data, origin| {
                seen.push((resref.to_string(), origin));
            })
            .expect("enumeration runs");
            seen.sort_by(|a, b| a.0.cmp(&b.0));
            seen
        }

        #[test]
        fn enumeration_reports_the_saves_flat_session_resources() {
            let mut vfs = GameVfs::new();
            vfs.mount_save(SAVE).expect("fixture save mounts");

            let factions = enumerate(&vfs, ResourceType::Fac);

            assert_eq!(
                factions,
                vec![("repute".to_string(), ResourceOrigin::Save { module: None })]
            );
        }

        #[test]
        fn enumeration_yields_the_saved_copy_instead_of_the_installs() {
            let (vfs, _dir) = mounted();

            let gits = enumerate(&vfs, ResourceType::Git);

            // One entry, not two: the saved copy replaces the install's rather
            // than joining it.
            assert_eq!(
                gits,
                vec![(
                    AREA.to_string(),
                    ResourceOrigin::Save {
                        module: Some(resref(MODULE))
                    }
                )]
            );
        }

        #[test]
        fn enumeration_still_reports_install_resources_the_save_lacks() {
            let (vfs, _dir) = mounted();

            let dialogue = enumerate(&vfs, ResourceType::Dlg);

            assert_eq!(dialogue.len(), 1);
            assert_eq!(dialogue[0].0, "greeting");
            assert!(matches!(dialogue[0].1, ResourceOrigin::Module { .. }));
        }

        #[test]
        fn enumeration_agrees_with_resolution() {
            // The contract: enumeration is the set of resources resolve can
            // currently return.
            let (vfs, _dir) = mounted();

            for kind in [ResourceType::Git, ResourceType::Are, ResourceType::Dlg] {
                for (name, origin) in enumerate(&vfs, kind) {
                    let hit = vfs.resolve(&resref(&name), code(kind)).unwrap_or_else(|| {
                        panic!("{name} ({kind:?}) enumerated but not resolvable")
                    });
                    assert_eq!(
                        hit.provenance.is_save(),
                        matches!(origin, ResourceOrigin::Save { .. }),
                        "{name} ({kind:?}) disagrees on whether it came from the save"
                    );
                }
            }
        }

        #[test]
        fn unloaded_modules_saved_state_is_excluded_and_named() {
            // The quicksave holds four modules; loading none of them means all
            // four are skipped by enumeration.
            let mut vfs = GameVfs::new();
            vfs.mount_save(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fixtures/saves/000000 - QUICKSAVE/SAVEGAME.sav"
            ))
            .expect("quicksave mounts");

            let excluded = vfs
                .enumeration_exclusions()
                .expect("four unloaded modules are skipped");
            assert_eq!(excluded.modules.len(), 4);

            let message = excluded.to_string();
            assert!(message.contains("tar_m02aa"), "{message}");
            assert!(message.contains("not loaded"), "{message}");
        }

        #[test]
        fn nothing_is_excluded_when_the_saves_only_module_is_loaded() {
            let (vfs, _dir) = mounted();

            assert!(vfs.enumeration_exclusions().is_none());
        }

        #[test]
        fn nothing_is_excluded_without_a_mounted_save() {
            assert!(GameVfs::new().enumeration_exclusions().is_none());
        }

        #[test]
        fn a_failed_mount_leaves_the_previous_save_in_place() {
            let temp = tempfile::tempdir().expect("temp dir");
            let bogus = temp.path().join("SAVEGAME.sav");
            fs::write(&bogus, b"not an archive").expect("write bogus archive");

            let mut vfs = GameVfs::new();
            vfs.mount_save(SAVE).expect("fixture save mounts");
            vfs.mount_save(&bogus).expect_err("bogus archive rejected");

            assert!(vfs.mounted_save().is_some());
        }
    }
}
