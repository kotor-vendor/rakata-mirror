//! Tiered, owned game-install VFS mirroring the engine's resolution
//! hierarchy.
//!
//! [`GameVfs`] mounts a game install with [`GameVfs::from_game_root`]
//! (loading `chitin.key` and the `Override/` directory) and walks
//! tiers from highest to lowest precedence to satisfy each
//! `(resref, type)` query. The active module tier and a future save
//! tier slot in at the top.
//!
//! ## Tier precedence (highest first)
//! 1. Extra overrides (caller-pushed [`OverrideSource`]s; last pushed
//!    wins among them) via [`GameVfs::push_override`] /
//!    [`GameVfs::with_override`].
//! 2. Active module (composite of `.rim`, `_s.rim`, `_dlg.erf`,
//!    `.mod`). Public load API arrives in a follow-up phase.
//! 3. Install `Override/` directory ([`OverrideSource::load_from_directory`]).
//! 4. `chitin.key` / BIFs (seek-based read through [`Chitin`]).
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
use rakata_formats::{
    read_dds_from_bytes, read_mdl_from_bytes, read_tga_from_bytes, read_tpc_from_bytes, Mdl,
    MdlError, Tpc, TpcBinaryError,
};
use thiserror::Error;

use crate::chitin::{Chitin, ChitinError};
use crate::composite_module::{CompositeModule, CompositeModuleError, CompositeModuleSource};

use crate::util::{cmp_ascii_case_insensitive, trace_debug, trace_warn};

/// Source tier and tier-specific provenance for one
/// enumeration hit.
///
/// Distinct from [`ResolutionProvenance`] because enumeration
/// carries strictly more information: which extra-override layer
/// (by push index), which module under `modules/` (by name), or
/// which override-directory source label produced the hit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceOrigin {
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
    /// Resource came from KEY/BIF lookup (the install's
    /// `chitin.key`).
    KeyBif {
        /// BIF index selected from KEY packed resource ID.
        bif_index: u32,
        /// Packed resource ID selected from KEY table.
        resource_id: ResourceId,
    },
}

impl ResolutionProvenance {
    /// Returns `true` when this hit came from an override entry.
    pub fn is_override(self) -> bool {
        match self {
            Self::Override => true,
            Self::Composite(_) => false,
            Self::KeyBif { .. } => false,
        }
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
    /// Payload bytes.
    pub data: Vec<u8>,
    /// Stable source label (for deterministic collision tie-breaking).
    pub source_label: String,
}

/// Input model used to build deterministic override sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverrideInput {
    /// Resource name (validated to [`ResRef`]).
    pub resref: String,
    /// Resource type.
    pub resource_type: ResourceTypeCode,
    /// Payload bytes.
    pub data: Vec<u8>,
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

/// In-memory override source with deterministic duplicate handling.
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

    /// Builds an override source from unsorted inputs.
    ///
    /// Inputs are sorted by source label (case-insensitive, then original text)
    /// before insertion to keep collision outcomes deterministic.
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
            source.add_entry(
                &input.resref,
                input.resource_type,
                input.data,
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
    /// `Ok(Self::new())`; other I/O failures surface as
    /// [`GameVfsError::Io`].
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

            let data = std::fs::read(&file_path).map_err(|source| GameVfsError::Io {
                path: file_path.clone(),
                source,
            })?;
            let source_label = entry.file_name().to_string_lossy().into_owned();
            inputs.push(OverrideInput {
                resref: stem.to_string(),
                resource_type: ResourceTypeCode::from(resource_type),
                data,
                source_label,
            });
        }

        Self::from_inputs(inputs)
    }

    /// Adds one override entry.
    ///
    /// Duplicate canonical keys are ignored after the first match and recorded
    /// in [`Self::collisions`].
    pub fn add_entry(
        &mut self,
        resref: &str,
        resource_type: ResourceTypeCode,
        data: Vec<u8>,
        source_label: impl Into<String>,
    ) -> Result<(), GameVfsError> {
        #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(this, data, source_label), fields(resref = resref, resource_type = resource_type.raw_id())))]
        fn add_entry_inner(
            this: &mut OverrideSource,
            resref: &str,
            resource_type: ResourceTypeCode,
            data: Vec<u8>,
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
                data,
                source_label,
            });
            this.key_index.insert(key, index);
            Ok(())
        }
        add_entry_inner(self, resref, resource_type, data, source_label)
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
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, resource_type = resource_type.raw_id())))]
    pub fn resolve(&self, resref: &ResRef, resource_type: ResourceTypeCode) -> Option<&[u8]> {
        let resolved = self
            .key_index
            .get(&(*resref, resource_type))
            .and_then(|index| self.entries.get(*index))
            .map(|entry| entry.data.as_slice());
        trace_debug!(resolved = resolved.is_some(), "override lookup complete");
        resolved
    }
}

/// Tiered, owned game-install VFS modelling the engine's resolution
/// hierarchy.
///
/// Tiers, highest precedence first:
/// 1. Extra overrides pushed by the caller (last-pushed wins among
///    them) via [`Self::push_override`] / [`Self::with_override`].
/// 2. Active module (`CompositeModule`), mounted by
///    [`Self::load_module`] and cleared by [`Self::unload_module`].
/// 3. The game install's `Override/` directory loaded at
///    [`Self::from_game_root`] time.
/// 4. `chitin.key` / BIFs.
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
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", fields(game_root = %game_root.as_ref().display())))]
    pub fn from_game_root(game_root: impl AsRef<Path>) -> Result<Self, GameVfsError> {
        let game_root = game_root.as_ref().to_path_buf();
        let chitin = Chitin::read_from_root(&game_root)?;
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
        })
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
    /// disk. Returns [`GameVfsError::NoGameRoot`] when the VFS was
    /// constructed via [`Self::new`] rather than
    /// [`Self::from_game_root`], and [`GameVfsError::ModuleNotFound`]
    /// when no source files exist for `name` under `modules/`.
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
    /// Returns [`GameVfsError::NoGameRoot`] when the VFS has no
    /// game root and [`GameVfsError::ModuleNotFound`] when no
    /// archive files exist for `name`.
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
    /// same as `load_module` does. Returns
    /// [`GameVfsError::ModuleNotFound`] when no archive files
    /// exist for `name` under `directory`.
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
    /// when no `modules/` directory exists; only errors on real
    /// filesystem failures (permissions, etc.).
    ///
    /// Returns [`GameVfsError::NoGameRoot`] when the VFS has no
    /// game root.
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
    /// suffix files exist; only errors on real filesystem
    /// failures.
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
    /// precedence order (extras → active module → modules under
    /// `modules/` → override directory → chitin). The callback fires
    /// with the winning bytes and the [`ResourceOrigin`] of the hit.
    /// `active_module` is not mutated.
    ///
    /// Returns [`GameVfsError::NoGameRoot`] if the VFS has no game
    /// root and there are modules to enumerate; an empty
    /// `extra_overrides` and missing `chitin` / `override_dir`
    /// surface as zero callback calls, not an error.
    pub fn for_each_resource<F>(
        &self,
        resource_type: ResourceType,
        mut callback: F,
    ) -> Result<(), GameVfsError>
    where
        F: FnMut(&ResRef, &[u8], ResourceOrigin),
    {
        self.walk_tiers(resource_type, |resref, data, origin, _module_ctx| {
            callback(resref, data, origin);
        })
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
    pub fn for_each_resource_pair<F>(
        &self,
        primary_type: ResourceType,
        companion_type: ResourceType,
        mut callback: F,
    ) -> Result<(), GameVfsError>
    where
        F: FnMut(&ResRef, &[u8], Option<&[u8]>, ResourceOrigin),
    {
        let companion_code = ResourceTypeCode::from(companion_type);
        self.walk_tiers(primary_type, |resref, data, origin, module_ctx| {
            let companion = self.resolve_with_module_override(
                resref,
                companion_code,
                module_ctx.or(self.active_module.as_ref()),
            );
            let companion_data = companion.as_ref().map(|r| r.data.as_ref());
            callback(resref, data, companion_data, origin);
        })
    }

    /// Shared tier walk for [`Self::for_each_resource`] and
    /// [`Self::for_each_resource_pair`].
    ///
    /// The callback receives `module_ctx = Some(&module)` when the
    /// hit came from tier 2 (active module) or tier 3 (transient
    /// module under `modules/`), so the paired enumerator can do
    /// companion lookups against the right module. Other tiers pass
    /// `None`.
    fn walk_tiers<F>(
        &self,
        resource_type: ResourceType,
        mut callback: F,
    ) -> Result<(), GameVfsError>
    where
        F: FnMut(&ResRef, &[u8], ResourceOrigin, Option<&CompositeModule>),
    {
        use std::collections::HashSet;
        let type_code = ResourceTypeCode::from(resource_type);
        let mut seen: HashSet<ResRef> = HashSet::new();

        // Tier 1: extra overrides (last pushed has highest precedence).
        for (idx, source) in self.extra_overrides.iter().enumerate().rev() {
            for entry in source.entries() {
                if entry.resource_type != type_code {
                    continue;
                }
                if !seen.insert(entry.resref) {
                    continue;
                }
                callback(
                    &entry.resref,
                    &entry.data,
                    ResourceOrigin::ExtraOverride {
                        tier_index: idx,
                        source_label: entry.source_label.clone(),
                    },
                    None,
                );
            }
        }

        // Tier 2: active module.
        if let Some(module) = &self.active_module {
            for item in module.iter_resources(type_code) {
                // A resource whose bytes cannot be read is reported and
                // skipped; enumeration keeps walking the healthy remainder.
                let (resref, data, source) = match item {
                    Ok(item) => item,
                    Err(error) => {
                        trace_warn!(error = %error, "skipping unreadable module resource");
                        let _ = &error;
                        continue;
                    }
                };
                if !seen.insert(resref) {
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

        // Tier 3: every other module under modules/ (enumerated for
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
                            let _ = &error;
                            continue;
                        }
                    };
                    if !seen.contains(&resref) {
                        seen.insert(resref);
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

        // Tier 4: install override directory.
        for entry in self.override_dir.entries() {
            if entry.resource_type != type_code {
                continue;
            }
            if !seen.insert(entry.resref) {
                continue;
            }
            callback(
                &entry.resref,
                &entry.data,
                ResourceOrigin::OverrideDir {
                    source_label: entry.source_label.clone(),
                },
                None,
            );
        }

        // Tier 5: chitin.
        if let Some(chitin) = &self.chitin {
            let key = chitin.key();
            for entry in &key.resources {
                if entry.resource_type != type_code {
                    continue;
                }
                if seen.contains(&entry.resref) {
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
                        let _ = err;
                        continue;
                    }
                };
                seen.insert(entry.resref);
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

        Ok(())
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
        self.resolve_with_module_override(resref, resource_type, self.active_module.as_ref())
    }

    /// Tier walk with a substitutable tier-2 module.
    ///
    /// Behaves identically to [`Self::resolve`] except `module` takes
    /// the place of `self.active_module` for the duration of this
    /// call. Used by [`Self::for_each_resource_pair`] so a companion
    /// lookup against a transient module (one being enumerated under
    /// `modules/` but not currently active) sees that module's
    /// resources in the tier-2 slot.
    fn resolve_with_module_override<'a>(
        &'a self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
        module: Option<&'a CompositeModule>,
    ) -> Option<GameVfsResult<'a>> {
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
                    data: Cow::Borrowed(data),
                });
            }
        }

        // Tier 2: active module (or caller-supplied stand-in).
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
                    let _ = &error;
                }
            }
        }

        // Tier 3: install `Override/`.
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
                data: Cow::Borrowed(data),
            });
        }

        // Tier 4: chitin.key / BIFs (seek-based).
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
                        let _ = err;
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
            data: b"override".to_vec(),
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
                data: b"late".to_vec(),
                source_label: "z_override/module.dlg".into(),
            },
            OverrideInput {
                resref: "MoDuLe".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Dlg),
                data: b"early".to_vec(),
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
            data: b"mipmap 0".to_vec(),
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
                data: b"texture".to_vec(),
                source_label: "override/module.tpc".into(),
            },
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Txi),
                data: b"mipmap 0".to_vec(),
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
                data: b"lower-texture".to_vec(),
                source_label: "lower/module.tpc".into(),
            },
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Txi),
                data: b"lower-txi".to_vec(),
                source_label: "lower/module.txi".into(),
            },
        ])
        .expect("lower override source");
        let higher = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            data: b"higher-txi".to_vec(),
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
                data: label.as_bytes().to_vec(),
                source_label: format!("override/module.{label}"),
            });
        }
        inputs.push(OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            data: b"mipmap 0".to_vec(),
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
                data: tpc_bytes.clone(),
                source_label: "override/module.tpc".into(),
            },
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Txi),
                data: b"external 1".to_vec(),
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
            data: b"bad".to_vec(),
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
            data: tpc_bytes,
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
                    .expect("must resolve"),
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
                    .expect("uti resolves"),
                b"upper ext",
            );
            let bastila = ResRef::new("p_bastila").expect("valid resref");
            assert_eq!(
                source
                    .resolve(&bastila, ResourceTypeCode::from(ResourceType::Utc))
                    .expect("utc resolves"),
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
}
