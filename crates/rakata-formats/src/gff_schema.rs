//! Schema types for GFF field validation.
//!
//! Defines [`GffType`], [`FieldSchema`], and the [`GffSchema`] trait used to
//! associate engine-derived field schemas with typed GFF resource wrappers.
//!
//! These types live in `rakata-formats` (next to [`GffValue`](crate::gff::GffValue))
//! so both `rakata-generics` (schema provider) and `rakata-lint` (schema consumer)
//! can depend on them without circular imports.

use crate::gff::GffValue;

/// Expected GFF field type, mirroring the variants of [`GffValue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GffType {
    /// `BYTE` - unsigned 8-bit integer.
    UInt8,
    /// `CHAR` - signed 8-bit integer.
    Int8,
    /// `WORD` - unsigned 16-bit integer.
    UInt16,
    /// `SHORT` - signed 16-bit integer.
    Int16,
    /// `DWORD` - unsigned 32-bit integer.
    UInt32,
    /// `INT` - signed 32-bit integer.
    Int32,
    /// `DWORD64` - unsigned 64-bit integer.
    UInt64,
    /// `INT64` - signed 64-bit integer.
    Int64,
    /// `FLOAT` - 32-bit float.
    Single,
    /// `DOUBLE` - 64-bit float.
    Double,
    /// `CExoString` - variable-length string.
    String,
    /// `CResRef` - resource reference (max 16 chars).
    ResRef,
    /// `CExoLocString` - localized string with optional StrRef.
    LocalizedString,
    /// `VOID` - raw binary data.
    Binary,
    /// Nested struct.
    Struct,
    /// List of structs.
    List,
    /// Vector3 - 3 packed f32 values (position).
    Vector3,
    /// Vector4 - 4 packed f32 values (orientation/quaternion).
    Vector4,
}

impl GffType {
    /// Human-readable name matching the KotOR GFF wire-format type names.
    pub fn name(self) -> &'static str {
        match self {
            GffType::UInt8 => "BYTE",
            GffType::Int8 => "CHAR",
            GffType::UInt16 => "WORD",
            GffType::Int16 => "SHORT",
            GffType::UInt32 => "DWORD",
            GffType::Int32 => "INT",
            GffType::UInt64 => "DWORD64",
            GffType::Int64 => "INT64",
            GffType::Single => "FLOAT",
            GffType::Double => "DOUBLE",
            GffType::String => "CExoString",
            GffType::ResRef => "CResRef",
            GffType::LocalizedString => "CExoLocString",
            GffType::Binary => "VOID",
            GffType::Struct => "Struct",
            GffType::List => "List",
            GffType::Vector3 => "Vector",
            GffType::Vector4 => "Quaternion",
        }
    }
}

/// What the engine does with a label, in each direction.
///
/// A schema answers "what can a legitimate file contain", which is a wider
/// question than "what does the engine read". Labels the engine never reads
/// still appear in files the toolset wrote and in files the engine itself
/// wrote, so they belong in the schema; leaving them out would make an
/// unrecognized-field check fire once per shipped resource.
///
/// Keeping them in without saying they are dead is not much better. A
/// diagnostic can then only say the field is unrecognized, when the useful
/// message is that setting it does nothing and here is what the engine reads
/// instead. This is the axis that carries the difference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldLife {
    /// The engine reads this label at this path, and somebody established that.
    ///
    /// Carries a [`DocCitation`] for the same reason the dead variants carry a
    /// reason: an assertion nobody can check is worse than no assertion, and
    /// this axis had exactly that problem. `Live` used to be what an entry said
    /// when nobody had looked at liveness at all, so a generated table printed
    /// "reads it" over a thousand times and contradicted eleven of the fourteen
    /// pages it was generated alongside. Requiring the citation is what stops
    /// the unexamined state from wearing the answer's clothes.
    Live(DocCitation),
    /// Legitimate file content the engine never reads, with why.
    ///
    /// A modder trap: the label looks settable and has no effect. The
    /// canonical case is a value that lives on a blueprint, where the copy on
    /// an instance placement loses to the blueprint's with no overlay.
    ///
    /// The payload is the reason, phrased to finish the sentence "setting it
    /// has no effect, because ...", and it is a payload rather than an
    /// optional note so that no marking can exist without one. A diagnostic
    /// that can only say "this field is dead" tells an author less than the
    /// schema already knows; what makes it worth reading is "the engine takes
    /// a door's tag from the blueprint and ignores this".
    ///
    /// Two entries sharing a leaf label can carry different reasons, which is
    /// why the reason takes part in how diagnostics are grouped rather than
    /// only in how they read.
    ///
    /// # Before marking a field dead
    ///
    /// Ask whether anything writes over it after the read, not which struct the
    /// read was handed. "The blueprint wins" is not the rule and gets half the
    /// cases backwards; `docs/src/architecture.md` works through the pair of
    /// door fields that resolve in opposite directions.
    ReadOnlyDead(&'static str),
    /// The engine writes this label and never reads it back, with why.
    ///
    /// Distinct from [`Self::ReadOnlyDead`] in who put it there. Editing one
    /// of these is equally pointless, but a file missing it is not a file
    /// anyone authored wrong, so a diagnostic should not treat the two the
    /// same way.
    WriteOnlyDead(&'static str),
    /// Nobody has established whether the engine reads this label here.
    ///
    /// The initial state, and the only variant that is not an answer, which is
    /// the same role [`AbsentDefault::Unexamined`] plays on the absent-value
    /// axis. An entry here makes no claim in either direction: it is not
    /// evidence the field is live, and it is not evidence the field is dead.
    ///
    /// A consumer must not treat this as [`Self::Live`]. A diagnostic telling
    /// an author to fix a field nobody has checked is the failure
    /// `docs/src/internals/unread_fields.md` describes, arriving from the other
    /// side.
    Unexamined,
}

impl FieldLife {
    /// Whether the engine has been established not to read this label here.
    ///
    /// Exists because `!matches!(life, Live)` used to mean this and no longer
    /// does. Three call sites encoded that shorthand while the enum had two
    /// variants, and all three would have silently reclassified every
    /// unexamined entry as dead when the third arrived. Ask the question
    /// directly instead.
    pub fn is_dead(&self) -> bool {
        matches!(self, Self::ReadOnlyDead(_) | Self::WriteOnlyDead(_))
    }
}

/// A constant the engine resolves an absent field to.
///
/// # What this cannot express, and why that is deliberate
///
/// Not every [`GffType`] has a variant here. `Struct` and `List` never will,
/// since a container's absence is structural and belongs on
/// [`AbsentDefault::NotAConstant`]. The scalar gaps are `Int64`, `Double` and
/// `Binary`, and `LocalizedString` is covered only in its empty form.
///
/// Those are gaps rather than decisions, and the reason they are listed is
/// that a missing variant is invisible until a field wide enough to need it
/// turns up. `UInt64` was absent behind four `UInt32` id counters until the
/// fifth needed it; nothing was wrong with the four, and nothing reported the
/// gap until a compile error did. Naming the remaining six means the next one
/// is a known addition rather than a surprise.
///
/// Const-constructible so it can sit in the `static` schema tables, which is
/// why it does not reuse [`GffValue`] (whose string variants own a `String`).
///
/// Deliberately narrower than [`GffType`]: there is no `UInt64`, `Int64`,
/// `Double` or `Binary` variant because no audited page reports a default for
/// one. Add the variant when a page does, rather than picking an encoding for
/// a case nobody has traced.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DefaultValue {
    /// `BYTE`, and the usual home for a documented boolean default.
    UInt8(u8),
    /// `CHAR`.
    Int8(i8),
    /// `WORD`.
    UInt16(u16),
    /// `SHORT`.
    Int16(i16),
    /// `DWORD`. Also carries sentinels such as `OBJECT_INVALID`.
    UInt32(u32),
    /// `INT`.
    Int32(i32),
    /// `DWORD64`. The engine's id allocators are the only fields this wide
    /// that carry a documented default.
    UInt64(u64),
    /// `FLOAT`.
    Single(f32),
    /// The text a `CExoString` or `CResRef` resolves to.
    ///
    /// Usually `""`, but not always: a door's fifteen script slots are seeded
    /// with the literal `"default"` before any read runs, which is the
    /// mechanism behind the `traps.2da` hook fallback.
    Text(&'static str),
    /// A `CExoLocString` with no strref and no substrings.
    EmptyLocalizedString,
    /// The bytes a `VOID` field resolves to.
    ///
    /// A blob's absent-value is a fixed byte string rather than a scalar, and
    /// it is short: `PT_TUT_WND_SHOWN` copies in six zero bytes. Holding it
    /// here rather than leaving the reader to invent one is what keeps a
    /// `VOID` field on the same footing as every other width, since the omit
    /// rule and the reader both reach a default through this type.
    Binary(&'static [u8]),
    /// `Vector`.
    Vector3([f32; 3]),
    /// `Quaternion`.
    Vector4([f32; 4]),
}

impl DefaultValue {
    /// The GFF type this default is a value of.
    ///
    /// Lets a guard check a declared default against its entry's
    /// `expected_type`. A default written at the wrong width never matches
    /// anything, so without this check it reports as a reader mismatch
    /// forever and looks exactly like a real finding.
    ///
    /// [`Self::Text`] answers `String`; a resref default carries the same
    /// literal and is accepted against either by [`Self::matches`].
    pub fn gff_type(&self) -> GffType {
        match self {
            DefaultValue::UInt8(_) => GffType::UInt8,
            DefaultValue::Int8(_) => GffType::Int8,
            DefaultValue::UInt16(_) => GffType::UInt16,
            DefaultValue::Int16(_) => GffType::Int16,
            DefaultValue::UInt32(_) => GffType::UInt32,
            DefaultValue::UInt64(_) => GffType::UInt64,
            DefaultValue::Int32(_) => GffType::Int32,
            DefaultValue::Single(_) => GffType::Single,
            DefaultValue::Text(_) => GffType::String,
            DefaultValue::EmptyLocalizedString => GffType::LocalizedString,
            DefaultValue::Binary(_) => GffType::Binary,
            DefaultValue::Vector3(_) => GffType::Vector3,
            DefaultValue::Vector4(_) => GffType::Vector4,
        }
    }

    /// Returns whether `value` is what this default describes.
    ///
    /// Text compares against strings and resrefs alike, since the engine's
    /// seeded value is the same literal either way. Floats compare bitwise
    /// rather than by tolerance: both sides originate as a literal from an
    /// audited page, so a mismatch is a wrong constant rather than drift.
    pub fn matches(&self, value: &GffValue) -> bool {
        match (self, value) {
            (DefaultValue::UInt8(a), GffValue::UInt8(b)) => a == b,
            (DefaultValue::Int8(a), GffValue::Int8(b)) => a == b,
            (DefaultValue::UInt16(a), GffValue::UInt16(b)) => a == b,
            (DefaultValue::Int16(a), GffValue::Int16(b)) => a == b,
            (DefaultValue::UInt32(a), GffValue::UInt32(b)) => a == b,
            (DefaultValue::UInt64(a), GffValue::UInt64(b)) => a == b,
            (DefaultValue::Int32(a), GffValue::Int32(b)) => a == b,
            (DefaultValue::Int32(a), GffValue::StrRef(b)) => *a == b.raw(),
            (DefaultValue::Single(a), GffValue::Single(b)) => a.to_bits() == b.to_bits(),
            (DefaultValue::Text(a), GffValue::String(b)) => a == b,
            (DefaultValue::Text(a), GffValue::ResRef(b)) => b == a,
            (DefaultValue::EmptyLocalizedString, GffValue::LocalizedString(b)) => {
                b.string_ref.is_invalid() && b.substrings.is_empty()
            }
            (DefaultValue::Binary(a), GffValue::Binary(b)) => *a == b.as_slice(),
            (DefaultValue::Vector3(a), GffValue::Vector3(b)) => {
                a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
            }
            (DefaultValue::Vector4(a), GffValue::Vector4(b)) => {
                a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
            }
            _ => false,
        }
    }
}

/// Where an audited absent-value came from.
///
/// A short quotation of the finding rather than a page name, because one
/// sentence routinely answers a whole family: a single line of `utd.md` settles
/// all fifteen door script slots, and one of `uts.md` settles seven playback
/// scalars. Naming the finding is what lets a reader check the entry without
/// reading the page top to bottom, and it is what makes a stale entry visible
/// when the page changes under it.
///
/// No line numbers. They rot faster than the prose does.
///
/// # An empty citation is a build failure
///
/// This was a bare `&'static str`, so `""` satisfied the type and a test
/// checked for it afterwards. [`DocCitation::new`] is a `const fn` that
/// rejects an empty finding, which moves the check to the offending constant:
/// it cannot go stale, cannot pass vacuously, cannot accrete exceptions, and
/// cannot fire on unrelated work.
///
/// That matters more than tidiness here. The chain from engine to schema value
/// has several transcription steps and the guards only ever sat across the
/// last one; the citation is what addresses the earlier ones, so requiring it
/// is the part that has to be structural.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DocCitation(&'static str);

impl DocCitation {
    /// Records the finding an entry rests on.
    ///
    /// # Panics
    ///
    /// When `finding` is empty. In a `const` context, which is where every
    /// schema entry is built, that panic is a compile error naming the
    /// constant rather than a runtime one.
    pub const fn new(finding: &'static str) -> Self {
        assert!(
            !finding.is_empty(),
            "a citation has to name the finding it rests on"
        );
        Self(finding)
    }

    /// The finding, as written.
    pub const fn as_str(&self) -> &'static str {
        self.0
    }
}

impl core::fmt::Display for DocCitation {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(self.0)
    }
}

/// What a reader produces where the engine's answer is not a constant.
///
/// Sits beside the finding rather than inside it, because the two are facts
/// about different actors. The finding says what the engine does; this says
/// what we do when the engine's answer is not a value we can use. Folding
/// them into one slot is what the retired `Provisional` variant did, and it
/// meant recording our value erased the audit's own state: an entry nobody
/// had examined and an entry whose page was silent came out the same.
///
/// Only the [`AbsentDefault`] variants that carry no value of their own have
/// one of these. That is the structural half of the rule: a substitute cannot
/// be stated where the engine's answer is already known, because there is
/// nowhere to put it.
///
/// The other half is that this never reaches the omit rule.
/// [`AbsentDefault::value`] answers `None` wherever a substitute lives, so a
/// writer cannot drop a field because it matched a value nobody verified.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReaderSubstitute {
    /// No reader takes a value from this entry.
    ///
    /// Three things land here and they are all the same fact from the
    /// schema's side, that nothing downstream is deriving a value: the label
    /// is declared and not modelled, or the model represents absence
    /// directly the way an `Option` or a `Vec` does, or the view still
    /// restates its fallback in a hand-written reader and has not migrated.
    ///
    /// The third shrinks to nothing as views migrate, which is the point.
    NotDerived,
    /// The value a reader derives here.
    ///
    /// Ours, not the engine's, and it is evidence of nothing about the
    /// engine. What makes it safe to record is that the finding beside it
    /// still says what the audit found, and that no writer can reach it.
    Invented(DefaultValue),
}

/// What the engine holds for a label the file does not carry.
///
/// The two audited variants describe different engine mechanisms and read
/// differently in a diagnostic, so they stay apart. They behave identically
/// for everything this codebase does with them, because a typed view is always
/// built from bytes and never loaded onto an object that already holds state:
/// there is no prior value for a carry-over to carry. Both therefore reduce to
/// "compare against this constant" for the omit rule and the reader guard,
/// which is why those share one code path over [`Self::value`].
///
/// Every variant that claims to know something carries a [`DocCitation`],
/// which is what keeps the axis a record of audited findings rather than a
/// second copy of the reader.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AbsentDefault {
    /// The loader assigns unconditionally, and this is what it assigns when
    /// the field is absent.
    ///
    /// **The assignment is what happens whether or not the field was present,
    /// not the constant.** A present field supplies its own value; this
    /// records what lands when none does. The earlier wording said the loader
    /// stamps the constant regardless, which reads as overwriting a value the
    /// file carried, and that is true of no entry on this axis.
    ///
    /// What never survives is whatever the object already held, and that is
    /// the whole distinction from [`Self::Constructed`], where an absent field
    /// leaves the prior value in place. A placeable's trap flags are the clear
    /// case: the constructor arms all three, and an absent field lands `0`
    /// over them regardless.
    ///
    /// How the loader arrives at the constant is the citation's business
    /// rather than the variant's. A value reached by a presence check
    /// downstream of a read whose own default argument is something else is
    /// still this variant, because the question this axis answers is what the
    /// object holds afterwards.
    Stamped(DefaultValue, DocCitation),
    /// The loader leaves the object's own value alone; this is what a freshly
    /// constructed one holds.
    ///
    /// Reporting the mechanism without the value would leave the question
    /// open, so the constructed value is part of the answer rather than a
    /// footnote to it.
    Constructed(DefaultValue, DocCitation),
    /// Audited, and the answer is known, but it is not one constant.
    ///
    /// Three shapes land here, and the third differs in kind from the other two
    /// in a way that matters for how they get checked.
    ///
    /// The value can be a function of a sibling field (`Uti::MaxCharges`,
    /// `Utc::MovementRate`) or structured rather than scalar (`Utc::SkillList`,
    /// eight ranks no [`DefaultValue`] can hold). Both are computable from the
    /// file alone, so a per-field test can set the siblings and verify the
    /// reader.
    ///
    /// The third needs game data the view does not have: `Utp::LightState`
    /// resolves through a `placeables.2da` lookup. A per-field test cannot
    /// reach that without a table, and resolving it belongs at a layer that has
    /// one. **So a green across this group does not mean every member was
    /// exercised** -- check which ones the tests actually construct. The
    /// engine's behaviour for each is on the type's own page under
    /// `docs/src/formats/gff/`.
    ///
    /// Filed together anyway, because what the schema needs to say is the same
    /// for all three: the value is known, it is not a constant, and it must
    /// never be omitted on write.
    ///
    /// Carries a citation but no encoding of the answer. Encoding a derivation
    /// would mean a small expression language in a static table to serve a
    /// handful of fields, when the readers already do it in a line or two with
    /// the siblings in scope; encoding a structured value would mean a variant
    /// per shape; and encoding a 2DA lookup would mean the schema reaching for
    /// game data it has no business holding.
    ///
    /// **Not a synonym for [`Self::Unexamined`].** Folding these together would
    /// throw away an audit, and it would do real damage downstream: the danger
    /// list a consumer builds is unverified fields weighted by how often their
    /// fallback fires, so filing a known answer as unknown plants a permanent
    /// false alarm in the one output that ranking exists to produce.
    NotAConstant(DocCitation, ReaderSubstitute),
    /// Audited, and the engine ends up holding whatever was already in memory.
    ///
    /// Not an absent-value at all, which is the point. `Uti`'s seven
    /// `PropertiesList` scalars are each written behind their own presence
    /// flag, and the property array comes from an allocator that does not zero
    /// what it hands out, so an absent field on an otherwise-populated entry
    /// leaves that member holding whatever the heap had. An entry whose struct
    /// is empty outright leaves the same garbage a slot wide, because the array
    /// was already sized expecting it to be filled.
    ///
    /// The distance from [`Self::Unexamined`] is the same one
    /// [`Self::NotAConstant`] draws and matters for the same reason: this is a
    /// traced answer, so filing it as untraced would put it on a danger list
    /// built from what nobody has looked at.
    ///
    /// A reader has to substitute something. Whatever it picks is its own
    /// arbitrary deterministic choice and should say so, because the engine
    /// makes no such promise and a consumer that treats the value as real is
    /// reading a number the game never guaranteed.
    Undefined(DocCitation, ReaderSubstitute),
    /// The page was read, and it does not say what the engine holds here.
    ///
    /// A terminal state, and the reason this is separate from
    /// [`Self::Unexamined`]: those two were one variant, which made the
    /// initial state and the finished state the same token. A count of them
    /// could not distinguish "nobody has looked at this" from "somebody
    /// looked and the answer is not written down", so it could not say how
    /// much work was left.
    ///
    /// Carries a citation like every other traced variant. What it cites is
    /// what was read and found silent, which is what makes the claim
    /// checkable: a later page revision either answers the question or does
    /// not, and the citation says where to look.
    ///
    /// The distinction survives only if this is used. An entry left
    /// [`Self::Unexamined`] after a page pass is a false alarm on the danger
    /// list; an entry marked here without the page having been read is worse,
    /// because it claims an audit that did not happen.
    Unanswered(DocCitation, ReaderSubstitute),
    /// Nobody has looked yet.
    ///
    /// The initial state, and the only variant that is not an answer. A
    /// writer must emit a field in this state, since omitting it would bet on
    /// a substitution nobody has checked.
    ///
    /// The one variant with no citation, because nothing has been read. It
    /// still carries a [`ReaderSubstitute`], and that is not a contradiction:
    /// a reader modelling the field has to produce something whether or not
    /// anybody has audited the engine, and recording our value here is what
    /// stops it being invisible in a hand-written `unwrap_or`. What it must
    /// not do is look like an answer, which is why it sits in its own slot
    /// rather than turning this into a valued variant.
    Unexamined(ReaderSubstitute),
}

impl AbsentDefault {
    /// The constant the engine ends up holding, when it is one.
    ///
    /// `None` for every variant that records something other than a literal,
    /// **including where one of those carries a [`ReaderSubstitute`]**. That
    /// is what keeps all of them out of the omit rule: a writer consults this
    /// to decide whether a value equals its default and may therefore be left
    /// out, and dropping a field because it matched a value nobody verified
    /// turns a guess into authoritative bytes in a player's save.
    ///
    /// Use [`Self::substitute`] to ask what a reader should produce.
    pub fn value(&self) -> Option<DefaultValue> {
        match self {
            AbsentDefault::Stamped(v, _) | AbsentDefault::Constructed(v, _) => Some(*v),
            AbsentDefault::NotAConstant(_, _)
            | AbsentDefault::Undefined(_, _)
            | AbsentDefault::Unanswered(_, _)
            | AbsentDefault::Unexamined(_) => None,
        }
    }

    /// What a reader substitutes when the file omits this label.
    ///
    /// The audited constant where there is one, and the reader's own
    /// [`ReaderSubstitute::Invented`] value where there is not. This is the
    /// reader's side of the split: one definition per field driving the
    /// reader, so a fallback is derived from the entry rather than restated
    /// beside it.
    ///
    /// Wider than [`Self::value`] by exactly the invented substitutes, and
    /// the difference is the whole point. A reader needs a value for a field
    /// the engine has no constant for; a writer must not treat that value as
    /// a default worth omitting against.
    ///
    /// `const` so a reader can extract its fallback at compile time. That is
    /// what turns a width disagreement between a schema default and the field
    /// it feeds into a build failure rather than a runtime fallback: a
    /// `DefaultValue::Text` reaching a `u8` field has nowhere to go, and the
    /// extraction that notices is itself a `const fn`.
    pub const fn substitute(&self) -> Option<DefaultValue> {
        match self {
            AbsentDefault::Stamped(v, _) | AbsentDefault::Constructed(v, _) => Some(*v),
            AbsentDefault::NotAConstant(_, ReaderSubstitute::Invented(v))
            | AbsentDefault::Undefined(_, ReaderSubstitute::Invented(v))
            | AbsentDefault::Unanswered(_, ReaderSubstitute::Invented(v))
            | AbsentDefault::Unexamined(ReaderSubstitute::Invented(v)) => Some(*v),
            AbsentDefault::NotAConstant(_, ReaderSubstitute::NotDerived)
            | AbsentDefault::Undefined(_, ReaderSubstitute::NotDerived)
            | AbsentDefault::Unanswered(_, ReaderSubstitute::NotDerived)
            | AbsentDefault::Unexamined(ReaderSubstitute::NotDerived) => None,
        }
    }

    /// The audited finding this entry rests on.
    ///
    /// `None` only for [`Self::Unexamined`]. Every entry that claims to know
    /// something, including that the page is silent, says where it looked.
    pub fn citation(&self) -> Option<DocCitation> {
        match self {
            AbsentDefault::Stamped(_, doc)
            | AbsentDefault::Constructed(_, doc)
            | AbsentDefault::NotAConstant(doc, _)
            | AbsentDefault::Undefined(doc, _)
            | AbsentDefault::Unanswered(doc, _) => Some(*doc),
            AbsentDefault::Unexamined(_) => None,
        }
    }
}

/// The equality test a view omits a label under, when it omits one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OmitWhen {
    /// The held value equals this entry's audited absent-value.
    AuditedConstant,
    /// The container holds nothing, which is what its absence leaves behind.
    ///
    /// A container has no [`DefaultValue`] by construction, so these can never
    /// be `AuditedConstant` however settled their behaviour is.
    Empty,
    /// The held value equals the sibling label its absent-value chains off.
    ///
    /// The payload names that sibling, so the entry states which chain the
    /// decision rests on and a test can check the label exists rather than
    /// trusting the write site to have picked the right one.
    Matches(&'static str),
}

/// A label this view stops emitting when it holds the engine's own default.
///
/// # The denominator is the point
///
/// `files` is how many files the label was looked for in when this was
/// measured, across the install and the save corpus together. It appeared in
/// none of them, which is the whole justification: a label no real file
/// carries is one we can stop writing without diverging from anything.
/// Recording the denominator rather than the conclusion is what makes the
/// claim re-checkable, and what makes one that later becomes wrong
/// identifiable rather than one of forty-six.
///
/// # Why this is an opt-in and not a rule
///
/// The rule it could have been is "omit whenever the held value equals the
/// audited constant", and at each site it looks identical. It is not the same
/// rule. It would also drop a label out of a file that carried it explicitly
/// at its default, which is a real change to somebody's data justified by a
/// constant we believe. The audit behind these constants corrected roughly
/// seventy-five that were wrong in shipping code, so "a constant we believe"
/// is not a small caveat.
///
/// An entry without one of these is written unconditionally, so forgetting
/// costs a redundant field rather than somebody's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OmitAtDefault {
    /// The equality test that decides whether to omit.
    pub when: OmitWhen,
    /// Files examined when this was measured. The label was in none.
    pub files: usize,
}

/// Schema definition for a single GFF field.
///
/// Describes a field that can legitimately appear in a particular GFF
/// resource type. Whether the engine reads it is [`FieldSchema::life`], not a
/// condition of being here.
#[derive(Debug, Clone)]
pub struct FieldSchema {
    /// GFF field label (e.g., `"Tag"`, `"Appearance_Type"`).
    pub label: &'static str,
    /// Expected GFF value type.
    pub expected_type: GffType,
    /// What the engine does with this label, in each direction.
    ///
    /// [`FieldLife::Live`] for a label somebody has established the engine
    /// reads, the dead variants for one established not to be read, and
    /// [`FieldLife::Unexamined`] where nobody has looked. The dead variants
    /// exist so a diagnostic can name what actually happens instead of
    /// reporting the label as unrecognized.
    pub life: FieldLife,
    /// Whether the engine misbehaves when this field is absent.
    ///
    /// Set this only where an audit says the loader does something worse than
    /// substitute a default. The one traced case aborts the containing
    /// structure outright, dropping a whole gun bank rather than loading it
    /// with a zero rate of fire, so "absent" and "absent and defaulted" are
    /// not the same outcome.
    ///
    /// An earlier version of this comment said the engine "typically falls
    /// back to a default" and treated the flag as a hint that the author
    /// probably meant to set the field. That was never audited, and the case
    /// we have since traced does the opposite. A field the loader defaults
    /// harmlessly is not required, however much an author might have meant to
    /// fill it in; leave it `false`.
    ///
    /// Consumed by `rakata-lint`'s SCHEMA-002, which warns on absence. The
    /// severity of that warning is the same for every required field, so this
    /// stays a `bool`: one audited failure mode is not two, and until there
    /// are more the type costs nothing to widen later.
    pub required: bool,
    /// What the engine holds when a file omits this label.
    ///
    /// Populated from the audited format pages only. The point of sourcing it
    /// from documentation rather than from the reader is that it can then
    /// disagree with the reader, which is the whole value of the guard built
    /// on it: a round-trip check compares a reader against a writer that
    /// shares its constants, so both being wrong together looks green.
    ///
    /// Per view, so the same label can resolve differently for different
    /// consumers. It does: an absent `TrapDetectable` is `1` on a door and `0`
    /// on a trigger, because a door carries its constructed value over while
    /// a trigger's read stamps a literal.
    pub absent: AbsentDefault,
    /// Sub-schema for List elements or Struct children. `None` for leaf fields.
    ///
    /// When present, validation recurses into each list element or the inner
    /// struct, checking fields against this child schema.
    pub children: Option<&'static [FieldSchema]>,
    /// Optional bounds check for numeric types.
    ///
    /// Defines min/max constraints that the engine actually honors before truncating.
    pub constraint: Option<FieldConstraint>,
    /// Whether this view stops emitting the label when it holds the engine's
    /// own default, and what it was measured against.
    ///
    /// Lives on the entry rather than in a table beside it because the two
    /// halves of the decision belong together: whether the label is one we
    /// stop writing, and the value that counts as its default. A table would
    /// be a second description of the same field, keyed by a name that has to
    /// stay in step with this one.
    pub omit_at_default: Option<OmitAtDefault>,
}

/// A numeric boundary constraint for engine value truncation/clamping.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldConstraint {
    /// Integer inclusive range `(min, max)`.
    RangeInt(i64, i64),
    /// Floating-point inclusive range `(min, max)`.
    RangeFloat(f64, f64),
}

/// One schema entry, paired with where in the resource it sits.
#[derive(Debug, Clone)]
pub struct SchemaEntry {
    /// The chain of labels leading here, outermost first. `[]` list levels and
    /// struct levels look the same, because the distinction matters to a
    /// consumer reading a file and not to one reading the schema.
    pub path: Vec<&'static str>,
    /// The entry itself.
    pub field: &'static FieldSchema,
}

impl SchemaEntry {
    /// How deep this entry sits. `1` is the resource's own top level.
    pub fn depth(&self) -> usize {
        self.path.len()
    }

    /// The path as a dotted string, for a diagnostic or a test failure.
    pub fn path_string(&self) -> String {
        self.path.join(".")
    }
}

/// Every entry in `schema`, including every child table, depth first.
///
/// **The default walk descends.** Reaching only the top level is the thing a
/// caller has to ask for, by filtering on [`SchemaEntry::depth`], because
/// opting in to descent is how three separate guards ended up checking a
/// fraction of what they claimed to cover. `children` is an `Option`, so every
/// walker written against it independently chose not to recurse: the
/// schema-label sweep passed on `children: None`, the writer-coverage guard
/// skipped any level reached through one, and the reader-defaults guard's floor
/// assertion proved it had arrived at the top and nowhere else. Three failures
/// of one shape are the shape's fault, not three oversights.
pub fn walk(schema: &'static [FieldSchema]) -> Vec<SchemaEntry> {
    let mut out = Vec::new();
    descend(schema, &mut Vec::new(), &mut out);
    out
}

fn descend(
    schema: &'static [FieldSchema],
    trail: &mut Vec<&'static str>,
    out: &mut Vec<SchemaEntry>,
) {
    for field in schema {
        trail.push(field.label);
        out.push(SchemaEntry {
            path: trail.clone(),
            field,
        });
        if let Some(children) = field.children {
            descend(children, trail, out);
        }
        trail.pop();
    }
}

/// Trait providing the engine-derived field schema for a GFF resource type.
///
/// Implemented by typed generics (e.g., `Utw`, `Utc`) to expose the full
/// engine schema - including fields not modeled as struct fields. The schema
/// is the single source of truth for GFF field validation.
///
/// # Example
///
/// ```
/// use rakata_formats::gff_schema::{AbsentDefault, FieldLife, FieldSchema, GffSchema, GffType, ReaderSubstitute};
///
/// struct MyType;
///
/// impl GffSchema for MyType {
///     fn schema() -> &'static [FieldSchema] {
///         &[
///             FieldSchema {
///                 label: "Tag",
///                 expected_type: GffType::String,
///                 life: FieldLife::Unexamined,
///                 required: false,
///                 absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
///                 children: None,
///                 constraint: None,
///                 omit_at_default: None,
///             },
///         ]
///     }
/// }
///
/// assert_eq!(MyType::schema().len(), 1);
/// ```
pub trait GffSchema {
    /// Returns the root field schema for this GFF resource type.
    fn schema() -> &'static [FieldSchema];
}

/// Map a [`GffValue`] variant to its corresponding [`GffType`].
///
/// Extension variants not part of the standard GFF V3.2 type set are mapped
/// to their logical equivalents:
/// - [`GffValue::Vector3`] -> [`GffType::Vector3`]
/// - [`GffValue::Vector4`] -> [`GffType::Vector4`]
/// - [`GffValue::StrRef`] -> [`GffType::UInt32`]
pub fn gff_value_type(value: &GffValue) -> GffType {
    match value {
        GffValue::UInt8(_) => GffType::UInt8,
        GffValue::Int8(_) => GffType::Int8,
        GffValue::UInt16(_) => GffType::UInt16,
        GffValue::Int16(_) => GffType::Int16,
        GffValue::UInt32(_) => GffType::UInt32,
        GffValue::Int32(_) => GffType::Int32,
        GffValue::UInt64(_) => GffType::UInt64,
        GffValue::Int64(_) => GffType::Int64,
        GffValue::Single(_) => GffType::Single,
        GffValue::Double(_) => GffType::Double,
        GffValue::String(_) => GffType::String,
        GffValue::ResRef(_) => GffType::ResRef,
        GffValue::LocalizedString(_) => GffType::LocalizedString,
        GffValue::Binary(_) => GffType::Binary,
        GffValue::Struct(_) => GffType::Struct,
        GffValue::List(_) => GffType::List,
        GffValue::Vector4(_) => GffType::Vector4,
        GffValue::Vector3(_) => GffType::Vector3,
        GffValue::StrRef(_) => GffType::UInt32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gff::GffLocalizedString;
    use rakata_core::StrRef;

    #[test]
    fn gff_type_name_roundtrip() {
        assert_eq!(GffType::UInt8.name(), "BYTE");
        assert_eq!(GffType::String.name(), "CExoString");
        assert_eq!(GffType::ResRef.name(), "CResRef");
        assert_eq!(GffType::LocalizedString.name(), "CExoLocString");
        assert_eq!(GffType::Binary.name(), "VOID");
        assert_eq!(GffType::List.name(), "List");
    }

    #[test]
    fn gff_value_type_maps_standard_types() {
        assert_eq!(gff_value_type(&GffValue::UInt8(0)), GffType::UInt8);
        assert_eq!(gff_value_type(&GffValue::Int32(0)), GffType::Int32);
        assert_eq!(
            gff_value_type(&GffValue::String("x".into())),
            GffType::String
        );
        assert_eq!(gff_value_type(&GffValue::resref_lit("x")), GffType::ResRef);
        assert_eq!(
            gff_value_type(&GffValue::LocalizedString(GffLocalizedString::new(
                StrRef::invalid()
            ))),
            GffType::LocalizedString
        );
        assert_eq!(gff_value_type(&GffValue::Binary(vec![])), GffType::Binary);
    }

    #[test]
    fn gff_value_type_maps_extension_types() {
        assert_eq!(
            gff_value_type(&GffValue::Vector3([0.0; 3])),
            GffType::Vector3
        );
        assert_eq!(
            gff_value_type(&GffValue::Vector4([0.0; 4])),
            GffType::Vector4
        );
        assert_eq!(
            gff_value_type(&GffValue::StrRef(StrRef::invalid())),
            GffType::UInt32
        );
    }

    #[test]
    fn text_default_matches_strings_and_resrefs_alike() {
        // A door's script slots are seeded with this literal, and the same
        // seeded value reaches us as a CExoString on one field and a CResRef
        // on another, so one default has to answer for both spellings.
        let seeded = DefaultValue::Text("default");
        assert!(seeded.matches(&GffValue::String("default".into())));
        assert!(seeded.matches(&GffValue::resref_lit("default")));
        assert!(!seeded.matches(&GffValue::String(String::new())));
        assert!(!DefaultValue::Text("").matches(&GffValue::resref_lit("default")));
    }

    #[test]
    fn a_default_does_not_match_across_types() {
        // `0` as a BYTE and `0` as an INT are different answers about what the
        // loader holds, so the guard built on this must not accept either for
        // the other.
        assert!(DefaultValue::UInt8(0).matches(&GffValue::UInt8(0)));
        assert!(!DefaultValue::UInt8(0).matches(&GffValue::Int32(0)));
        assert!(!DefaultValue::Int32(0).matches(&GffValue::UInt8(0)));
    }

    #[test]
    fn sentinel_defaults_are_distinguishable_from_zero() {
        // The two that would silently pass a comparison written against zero.
        assert!(DefaultValue::UInt8(0xFF).matches(&GffValue::UInt8(0xFF)));
        assert!(!DefaultValue::UInt8(0xFF).matches(&GffValue::UInt8(0)));
        assert!(DefaultValue::Single(-1.0).matches(&GffValue::Single(-1.0)));
        assert!(!DefaultValue::Single(-1.0).matches(&GffValue::Single(0.0)));
    }

    #[test]
    fn empty_localized_string_needs_both_halves_empty() {
        let mut carries_a_strref = GffLocalizedString::new(StrRef::from_raw(42));
        assert!(!DefaultValue::EmptyLocalizedString
            .matches(&GffValue::LocalizedString(carries_a_strref.clone())));
        carries_a_strref.string_ref = StrRef::invalid();
        assert!(DefaultValue::EmptyLocalizedString
            .matches(&GffValue::LocalizedString(carries_a_strref)));
    }

    #[test]
    fn only_the_audited_variants_yield_a_value_to_compare() {
        // What keeps NotAConstant and Unexamined out of both the omit rule and the
        // reader guard: neither can produce a constant to compare against.
        assert_eq!(
            AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("a page")).value(),
            Some(DefaultValue::UInt8(0))
        );
        assert_eq!(
            AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("a page")).value(),
            Some(DefaultValue::UInt8(1))
        );
        assert_eq!(
            AbsentDefault::NotAConstant(DocCitation::new("a page"), ReaderSubstitute::NotDerived)
                .value(),
            None
        );
        assert_eq!(
            AbsentDefault::Undefined(DocCitation::new("a page"), ReaderSubstitute::NotDerived)
                .value(),
            None
        );
        // Everything that claims to know something says where it learned it.
        assert_eq!(
            AbsentDefault::NotAConstant(DocCitation::new("a page"), ReaderSubstitute::NotDerived)
                .citation(),
            Some(DocCitation::new("a page"))
        );
        assert_eq!(
            AbsentDefault::Undefined(DocCitation::new("a page"), ReaderSubstitute::NotDerived)
                .citation(),
            Some(DocCitation::new("a page"))
        );
        assert_eq!(
            AbsentDefault::Unexamined(ReaderSubstitute::NotDerived).citation(),
            None
        );
        assert_eq!(
            AbsentDefault::Unexamined(ReaderSubstitute::NotDerived).value(),
            None
        );
    }

    // Evaluated at compile time, which is the point of `substitute` being
    // `const`: a reader extracting its fallback from an entry does so in a
    // const context, so a width mismatch is a build failure rather than a
    // runtime fallback. A plain unit test would pass either way.
    const INVENTED: AbsentDefault = AbsentDefault::Unanswered(
        DocCitation::new("a page: read, and it does not say what the engine holds"),
        ReaderSubstitute::Invented(DefaultValue::UInt8(3)),
    );
    const SUBSTITUTE: Option<DefaultValue> = INVENTED.substitute();

    #[test]
    fn the_substitute_is_available_in_a_const_context() {
        assert_eq!(SUBSTITUTE, Some(DefaultValue::UInt8(3)));
    }

    #[test]
    fn an_invented_substitute_is_readable_and_not_writable() {
        // The split is the whole point. A reader needs a value for a field
        // the engine has no constant for; a writer must not treat that value
        // as a default it may omit against, because omitting on a guess turns
        // the guess into bytes in somebody's save.
        assert_eq!(
            INVENTED.value(),
            None,
            "the omit rule reaches values through value(), so this has to be invisible there"
        );
        assert_eq!(INVENTED.substitute(), Some(DefaultValue::UInt8(3)));
    }

    #[test]
    fn substitute_widens_value_by_exactly_the_invented_ones() {
        // Falsifies the pair in both directions: an audited constant answers
        // both accessors, and a finding with nothing derived from it answers
        // neither. Without this, a substitute() that simply returned value()
        // would pass the test above on the invented case alone.
        let audited = AbsentDefault::Stamped(DefaultValue::UInt8(7), DocCitation::new("a page"));
        assert_eq!(audited.value(), Some(DefaultValue::UInt8(7)));
        assert_eq!(audited.substitute(), audited.value());

        let page = DocCitation::new("a page");
        for valueless in [
            AbsentDefault::NotAConstant(page, ReaderSubstitute::NotDerived),
            AbsentDefault::Undefined(page, ReaderSubstitute::NotDerived),
            AbsentDefault::Unanswered(page, ReaderSubstitute::NotDerived),
            AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        ] {
            assert_eq!(valueless.value(), None, "{valueless:?}");
            assert_eq!(valueless.substitute(), None, "{valueless:?}");
        }

        // And every finding can carry one, including the one that has not
        // been looked at, without any of them becoming writable.
        for invented in [
            AbsentDefault::NotAConstant(page, ReaderSubstitute::Invented(DefaultValue::UInt8(1))),
            AbsentDefault::Undefined(page, ReaderSubstitute::Invented(DefaultValue::UInt8(1))),
            AbsentDefault::Unanswered(page, ReaderSubstitute::Invented(DefaultValue::UInt8(1))),
            AbsentDefault::Unexamined(ReaderSubstitute::Invented(DefaultValue::UInt8(1))),
        ] {
            assert_eq!(invented.substitute(), Some(DefaultValue::UInt8(1)));
            assert_eq!(invented.value(), None, "{invented:?}");
        }
    }

    #[test]
    fn recording_our_value_does_not_disturb_the_finding() {
        // The reason the two are separate slots. An entry nobody examined and
        // an entry whose page was read and found silent stay distinguishable
        // after a reader's value is recorded on either.
        let page = DocCitation::new("a page: read, and it does not say");
        let silent =
            AbsentDefault::Unanswered(page, ReaderSubstitute::Invented(DefaultValue::UInt8(0)));
        let unlooked =
            AbsentDefault::Unexamined(ReaderSubstitute::Invented(DefaultValue::UInt8(0)));

        assert_eq!(silent.substitute(), unlooked.substitute());
        assert_eq!(silent.citation(), Some(page));
        assert_eq!(
            unlooked.citation(),
            None,
            "an unexamined entry cites nothing"
        );
    }

    #[test]
    fn gff_schema_trait_is_implementable() {
        struct TestType;
        impl GffSchema for TestType {
            fn schema() -> &'static [FieldSchema] {
                &[FieldSchema {
                    label: "Tag",
                    expected_type: GffType::String,
                    life: FieldLife::Unexamined,
                    required: false,
                    absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                    children: None,
                    constraint: None,
                    omit_at_default: None,
                }]
            }
        }
        assert_eq!(TestType::schema().len(), 1);
        assert_eq!(TestType::schema()[0].label, "Tag");
    }
}
