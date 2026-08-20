//! One declaration per field, emitting the reader, the writer and the schema.
//!
//! A hand-written view states each field's default twice: once in the schema
//! entry that records what the engine holds, and once in the reader's
//! `unwrap_or`. Nothing stops the two drifting, which is what the absent-default
//! guard existed to catch. [`gff_view!`] removes the second copy rather than
//! checking it: there is one literal in the declaration and the reader, the
//! writer and the schema entry are all emitted from it.
//!
//! ## The declaration names the width
//!
//! `macro_rules!` cannot dispatch on a field's Rust type, so each field says
//! which width it is. That is not a workaround. The width picks the reader
//! helper, the `GffValue` constructor, the `GffType` and how the declared
//! literal becomes a value, so a default of the wrong shape for its field does
//! not compile.
//!
//! ## What it does not express
//!
//! Fields the macro cannot emit are written by hand in the same `impl` blocks,
//! which is why the generated halves are separate methods a hand-written one
//! can call. An escape hatch that restates a label or a default is the
//! duplication coming back, so a hand-written field carries its own schema
//! entry and is not declared here at all.
//!
//! That hatch is not available to a child type. A `nested` or `list` field is
//! read and written through the child's generated halves, so a hand-written
//! field on a child would be silently dropped in both directions. Child types
//! declare every field they carry.
//!
//! ## A child struct's id belongs to the field that holds it
//!
//! A GFF struct carries an id in its element header, and for a nested struct
//! or a list element that id is a fact about the holder rather than about the
//! type. `Equip_ItemList` is what settles it: there the id is the equip slot,
//! while `ItemList` in the same file is walked by position and never has its
//! ids read at all. One item type, two answers, so the type cannot own it.
//!
//! The declaration says which, and the schema does not: [`FieldSchema`] has no
//! slot for a list's element id, so whether the engine reads it is recorded in
//! the declaration's own doc comment.
//!
//! [`FieldSchema`]: crate::gff_schema::FieldSchema

/// Emits a typed GFF view from one declaration per field.
///
/// Each field reads `name: width "LABEL", life "...", <kind> <default>,
/// "..."`, where `<kind>` is `stamped` or `constructed` for an audited
/// constant and `notaconstant`, `undefined`, `unanswered` or `unexamined`
/// where the engine has none, and
/// the widths are `text`, `resref`, `bool`, `bool16`, `u8`, `u16`, `u32`,
/// `u64`, `i8`, `i16`, `i32`, `f32`, `void`, `vector3`, `vector4` and
/// `locstring`. A `children`
/// entry adds `id constant <n>`, which is the struct id its elements carry.
///
/// See the module docs for why the width is spelled out and what is left to
/// hand-written code.
#[macro_export]
macro_rules! gff_view {
    // -- width -> Rust type --
    (@ty text) => { ::std::string::String };
    (@ty resref) => { $crate::__gff_view_resref!() };
    (@ty u8) => { u8 };
    (@ty u16) => { u16 };
    (@ty u32) => { u32 };
    (@ty i32) => { i32 };
    (@ty f32) => { f32 };
    (@ty void) => { ::std::vec::Vec<u8> };
    (@ty bool) => { bool };
    (@ty bool16) => { bool };
    // A field the model keeps as a presence rather than a value. The engine
    // writes these behind their own presence flag, so collapsing one to a
    // value would make an absent field read as that value and write back as
    // present, putting a label into a file that never had it.
    (@ty opt_u8) => { ::std::option::Option<u8> };
    (@ty opt_u16) => { ::std::option::Option<u16> };
    (@ty opt_bool) => { ::std::option::Option<bool> };
    (@ty i8) => { i8 };
    (@ty i16) => { i16 };
    (@ty u64) => { u64 };
    (@ty vector3) => { [f32; 3] };
    (@ty vector4) => { [f32; 4] };
    (@ty locstring) => { $crate::GffLocalizedString };

    // -- width -> the reader helper --
    (@read text, $root:expr, $label:expr) => { $crate::gff::get_string($root, $label) };
    (@read resref, $root:expr, $label:expr) => { $crate::gff::get_resref($root, $label) };
    (@read u8, $root:expr, $label:expr) => { $crate::gff::get_u8($root, $label) };
    (@read u16, $root:expr, $label:expr) => { $crate::gff::get_u16($root, $label) };
    (@read u32, $root:expr, $label:expr) => { $crate::gff::get_u32($root, $label) };
    (@read i32, $root:expr, $label:expr) => { $crate::gff::get_i32($root, $label) };
    (@read f32, $root:expr, $label:expr) => { $crate::gff::get_f32($root, $label) };
    (@read void, $root:expr, $label:expr) => {
        $crate::gff::get_binary($root, $label).map(<[u8]>::to_vec)
    };
    (@read bool, $root:expr, $label:expr) => { $crate::gff::get_bool($root, $label) };
    (@read bool16, $root:expr, $label:expr) => { $crate::gff::get_bool($root, $label) };
    (@read i8, $root:expr, $label:expr) => { $crate::gff::get_i8($root, $label) };
    (@read i16, $root:expr, $label:expr) => { $crate::gff::get_i16($root, $label) };
    (@read u64, $root:expr, $label:expr) => { $crate::gff::get_u64($root, $label) };
    (@read vector3, $root:expr, $label:expr) => {
        match $root.field($label) {
            ::std::option::Option::Some($crate::GffValue::Vector3(v)) => {
                ::std::option::Option::Some(*v)
            }
            _ => ::std::option::Option::None,
        }
    };
    (@read vector4, $root:expr, $label:expr) => {
        match $root.field($label) {
            ::std::option::Option::Some($crate::GffValue::Vector4(v)) => {
                ::std::option::Option::Some(*v)
            }
            _ => ::std::option::Option::None,
        }
    };
    (@read locstring, $root:expr, $label:expr) => {
        $crate::gff::get_locstring($root, $label).cloned()
    };

    // -- reading a declared field, which an `option` width does differently --
    //
    // Every other width reads through a fallback; an `option` keeps the
    // `None` the getter already returns, because the absence is the value.
    (@readfield opt_u8, $root:expr, $label:expr, $d:expr) => {
        $crate::gff::get_u8($root, $label)
    };
    (@readfield opt_u16, $root:expr, $label:expr, $d:expr) => {
        $crate::gff::get_u16($root, $label)
    };
    (@readfield opt_bool, $root:expr, $label:expr, $d:expr) => {
        $crate::gff::get_bool($root, $label)
    };
    (@readfield $w:tt, $root:expr, $label:expr, $d:expr) => {
        $crate::gff_view!(@read $w, $root, $label)
            .unwrap_or_else(|| $crate::gff_view!(@owned $w, $d))
    };

    // -- writing a declared field, likewise --
    //
    // An absent `option` writes nothing at all. That is the half that makes
    // the round trip hold: a field the file did not carry does not reappear.
    (@writefield opt_u8, $root:expr, $schema:expr, $label:expr, $v:expr) => {
        if let ::std::option::Option::Some(inner) = $v {
            $crate::gff::upsert_unless_default($root, $schema, $label, $crate::GffValue::UInt8(inner));
        }
    };
    (@writefield opt_u16, $root:expr, $schema:expr, $label:expr, $v:expr) => {
        if let ::std::option::Option::Some(inner) = $v {
            $crate::gff::upsert_unless_default($root, $schema, $label, $crate::GffValue::UInt16(inner));
        }
    };
    (@writefield opt_bool, $root:expr, $schema:expr, $label:expr, $v:expr) => {
        if let ::std::option::Option::Some(inner) = $v {
            $crate::gff::upsert_unless_default(
                $root, $schema, $label, $crate::GffValue::UInt8(u8::from(inner)),
            );
        }
    };
    (@writefield $w:tt, $root:expr, $schema:expr, $label:expr, $v:expr) => {
        $crate::gff::upsert_unless_default(
            $root, $schema, $label, $crate::gff_view!(@value $w, $v),
        );
    };

    // -- width -> the GffValue constructor --
    (@value text, $v:expr) => { $crate::GffValue::String($v.clone()) };
    (@value resref, $v:expr) => { $crate::GffValue::ResRef($v) };
    (@value u8, $v:expr) => { $crate::GffValue::UInt8($v) };
    (@value u16, $v:expr) => { $crate::GffValue::UInt16($v) };
    (@value u32, $v:expr) => { $crate::GffValue::UInt32($v) };
    (@value i32, $v:expr) => { $crate::GffValue::Int32($v) };
    (@value f32, $v:expr) => { $crate::GffValue::Single($v) };
    (@value void, $v:expr) => { $crate::GffValue::Binary($v.clone()) };
    (@value bool, $v:expr) => { $crate::GffValue::UInt8(u8::from($v)) };
    (@value bool16, $v:expr) => { $crate::GffValue::UInt16(u16::from($v)) };
    (@value i8, $v:expr) => { $crate::GffValue::Int8($v) };
    (@value i16, $v:expr) => { $crate::GffValue::Int16($v) };
    (@value u64, $v:expr) => { $crate::GffValue::UInt64($v) };
    (@value vector3, $v:expr) => { $crate::GffValue::Vector3($v) };
    (@value vector4, $v:expr) => { $crate::GffValue::Vector4($v) };
    (@value locstring, $v:expr) => { $crate::GffValue::LocalizedString($v.clone()) };

    // -- width -> the schema's declared type --
    (@gfftype text) => { $crate::gff_schema::GffType::String };
    (@gfftype resref) => { $crate::gff_schema::GffType::ResRef };
    (@gfftype u8) => { $crate::gff_schema::GffType::UInt8 };
    (@gfftype u16) => { $crate::gff_schema::GffType::UInt16 };
    (@gfftype u32) => { $crate::gff_schema::GffType::UInt32 };
    (@gfftype i32) => { $crate::gff_schema::GffType::Int32 };
    (@gfftype f32) => { $crate::gff_schema::GffType::Single };
    (@gfftype void) => { $crate::gff_schema::GffType::Binary };
    (@gfftype bool) => { $crate::gff_schema::GffType::UInt8 };
    (@gfftype bool16) => { $crate::gff_schema::GffType::UInt16 };
    (@gfftype opt_u8) => { $crate::gff_schema::GffType::UInt8 };
    (@gfftype opt_u16) => { $crate::gff_schema::GffType::UInt16 };
    (@gfftype opt_bool) => { $crate::gff_schema::GffType::UInt8 };
    (@gfftype i8) => { $crate::gff_schema::GffType::Int8 };
    (@gfftype i16) => { $crate::gff_schema::GffType::Int16 };
    (@gfftype u64) => { $crate::gff_schema::GffType::UInt64 };
    (@gfftype vector3) => { $crate::gff_schema::GffType::Vector3 };
    (@gfftype vector4) => { $crate::gff_schema::GffType::Vector4 };
    (@gfftype locstring) => { $crate::gff_schema::GffType::LocalizedString };
    // No matching `@ty`, `@read` or `@dv`. A list has no scalar reading and
    // no literal default, so this width only reaches a `schema only` entry
    // declared `notaconstant`, where the type is all the entry needs.
    (@gfftype list) => { $crate::gff_schema::GffType::List };

    // -- width -> the declared literal as a DefaultValue --
    (@dv text, $d:expr) => { $crate::gff_schema::DefaultValue::Text($d) };
    (@dv resref, $d:expr) => { $crate::gff_schema::DefaultValue::Text($d) };
    (@dv u8, $d:expr) => { $crate::gff_schema::DefaultValue::UInt8($d) };
    (@dv u16, $d:expr) => { $crate::gff_schema::DefaultValue::UInt16($d) };
    (@dv u32, $d:expr) => { $crate::gff_schema::DefaultValue::UInt32($d) };
    (@dv i32, $d:expr) => { $crate::gff_schema::DefaultValue::Int32($d) };
    (@dv f32, $d:expr) => { $crate::gff_schema::DefaultValue::Single($d) };
    (@dv void, $d:expr) => { $crate::gff_schema::DefaultValue::Binary($d) };
    // A flag is a `BYTE` on disk and a `bool` in the model, so the schema
    // records the byte the file holds while the declaration reads as the
    // flag it is. `u8::from` is not const, hence the branch.
    (@dv bool, $d:expr) => {
        $crate::gff_schema::DefaultValue::UInt8(if $d { 1 } else { 0 })
    };
    // A flag the file holds as a `WORD` rather than a `BYTE`. One field in
    // the fourteen is like this, `Fac`'s `FactionGlobal`, and the width has
    // to say so because the schema records the encoding the file uses.
    (@dv bool16, $d:expr) => {
        $crate::gff_schema::DefaultValue::UInt16(if $d { 1 } else { 0 })
    };
    // The declared literal still records what the engine holds, because the
    // schema describes the engine rather than the model. What it does not
    // become is a substitute; see `@substitute`.
    (@dv opt_u8, $d:expr) => { $crate::gff_schema::DefaultValue::UInt8($d) };
    (@dv opt_u16, $d:expr) => { $crate::gff_schema::DefaultValue::UInt16($d) };
    (@dv opt_bool, $d:expr) => {
        $crate::gff_schema::DefaultValue::UInt8(if $d { 1 } else { 0 })
    };
    (@dv i8, $d:expr) => { $crate::gff_schema::DefaultValue::Int8($d) };
    (@dv i16, $d:expr) => { $crate::gff_schema::DefaultValue::Int16($d) };
    (@dv u64, $d:expr) => { $crate::gff_schema::DefaultValue::UInt64($d) };
    (@dv vector3, $d:expr) => { $crate::gff_schema::DefaultValue::Vector3($d) };
    (@dv vector4, $d:expr) => { $crate::gff_schema::DefaultValue::Vector4($d) };
    // The only localized-string default the engine has is the empty one, so
    // the declaration writes `()` and neither arm reads it.
    (@dv locstring, $d:expr) => { $crate::gff_schema::DefaultValue::EmptyLocalizedString };

    // -- width -> the declared literal as a live value --
    //
    // The same token that becomes the schema's DefaultValue becomes the
    // reader's fallback and the view's `Default`, which is what makes them one
    // fact rather than three copies of one.
    (@owned text, $d:expr) => { ::std::string::String::from($d) };
    (@owned resref, $d:expr) => { $crate::__gff_view_resref_from!($d) };
    (@owned u8, $d:expr) => { $d };
    (@owned u16, $d:expr) => { $d };
    (@owned u32, $d:expr) => { $d };
    (@owned i32, $d:expr) => { $d };
    (@owned f32, $d:expr) => { $d };
    (@owned void, $d:expr) => { <[u8]>::to_vec($d) };
    (@owned bool, $d:expr) => { $d };
    (@owned bool16, $d:expr) => { $d };
    (@owned opt_u8, $d:expr) => { ::std::option::Option::None };
    (@owned opt_u16, $d:expr) => { ::std::option::Option::None };
    (@owned opt_bool, $d:expr) => { ::std::option::Option::None };
    (@owned i8, $d:expr) => { $d };
    (@owned i16, $d:expr) => { $d };
    (@owned u64, $d:expr) => { $d };
    (@owned vector3, $d:expr) => { $d };
    (@owned vector4, $d:expr) => { $d };
    (@owned locstring, $d:expr) => { <$crate::GffLocalizedString as ::std::default::Default>::default() };

    // -- liveness keyword -> the FieldLife it builds --
    //
    // Four spellings, and `unexamined` is the only one taking no argument
    // because it is the only one making no claim. Writing it out is the
    // point: there is no way to omit the clause and land here by default,
    // which is how `Live` came to mean both "the engine reads this" and
    // "nobody annotated liveness".
    (@life live, $why:literal) => {
        $crate::gff_schema::FieldLife::Live($crate::gff_schema::DocCitation::new($why))
    };
    (@life readonlydead, $why:literal) => {
        $crate::gff_schema::FieldLife::ReadOnlyDead($why)
    };
    (@life writeonlydead, $why:literal) => {
        $crate::gff_schema::FieldLife::WriteOnlyDead($why)
    };
    (@life unexamined,) => { $crate::gff_schema::FieldLife::Unexamined };

    // -- the two optional per-field clauses --
    //
    // `?` repetition rather than an arm per combination. Optional clauses are
    // where a fixed-order grammar turns into combinatorics, and these two
    // would already be four.
    //
    // `required` takes its value rather than being a bare keyword. A bare one
    // would have to be captured as an ident, which matches `constraint` too,
    // and two optional clauses that can both start with `, <ident>` are a
    // local ambiguity whichever order they go in.
    (@required) => { false };
    (@required $v:literal) => { $v };
    (@constraint) => { ::std::option::Option::None };
    (@constraint $c:expr) => { ::std::option::Option::Some($c) };
    (@omit) => { ::std::option::Option::None };
    (@omit $when:ident, $files:literal) => {
        ::std::option::Option::Some($crate::gff_schema::OmitAtDefault {
            when: $crate::gff_schema::OmitWhen::$when,
            files: $files,
        })
    };

    // -- the reader's substitute, where the finding carries no value --
    //
    // A declared field has a reader, so its declaration's value is what that
    // reader produces. A `schema only` label has none, so there is nothing to
    // derive and the slot says so.
    // An `option` field never has one. It models presence, so there is no
    // value it produces when the label is absent, and `NotDerived` is the
    // permanent answer rather than a state waiting to be filled in. Putting
    // these arms first is what makes an invented substitute on an `option`
    // field unrepresentable rather than discouraged.
    (@substitute opt_u8, $d:expr) => { $crate::gff_schema::ReaderSubstitute::NotDerived };
    (@substitute opt_u16, $d:expr) => { $crate::gff_schema::ReaderSubstitute::NotDerived };
    (@substitute opt_bool, $d:expr) => { $crate::gff_schema::ReaderSubstitute::NotDerived };
    (@substitute $w:tt, $d:expr) => {
        $crate::gff_schema::ReaderSubstitute::Invented($crate::gff_view!(@dv $w, $d))
    };

    // -- absent-variant keyword -> the AbsentDefault it builds --
    (@absent stamped, $w:tt, $d:expr, $sub:expr, $cite:expr) => {
        $crate::gff_schema::AbsentDefault::Stamped(
            $crate::gff_view!(@dv $w, $d),
            $crate::gff_schema::DocCitation::new($cite),
        )
    };
    (@absent constructed, $w:tt, $d:expr, $sub:expr, $cite:expr) => {
        $crate::gff_schema::AbsentDefault::Constructed(
            $crate::gff_view!(@dv $w, $d),
            $crate::gff_schema::DocCitation::new($cite),
        )
    };
    // Takes `()` where the others take a literal, because there is no
    // constant to take. Spelling it that way is what confines the kind to
    // `schema only`: a declared field feeds the same token to `@owned`, where
    // a unit reaching a `u8` field does not compile.
    (@absent notaconstant, $w:tt, $d:expr, $sub:expr, $cite:expr) => {
        $crate::gff_schema::AbsentDefault::NotAConstant(
            $crate::gff_schema::DocCitation::new($cite),
            $sub,
        )
    };
    // Three more that carry no value, alongside `notaconstant`. All four take
    // `()` and all four are confined to `schema only` by it: a declared field
    // feeds the same token to `@owned`, and a unit at a `u8` field does not
    // compile.
    //
    // On a declared field the same four take the value the reader produces,
    // which lands in the entry's `ReaderSubstitute` rather than in the
    // finding. That is what lets a field say both things at once: the engine
    // has no constant here, and this is what we hand back anyway.
    (@absent undefined, $w:tt, $d:expr, $sub:expr, $cite:expr) => {
        $crate::gff_schema::AbsentDefault::Undefined(
            $crate::gff_schema::DocCitation::new($cite),
            $sub,
        )
    };
    (@absent unanswered, $w:tt, $d:expr, $sub:expr, $cite:expr) => {
        $crate::gff_schema::AbsentDefault::Unanswered(
            $crate::gff_schema::DocCitation::new($cite),
            $sub,
        )
    };
    // The one absent-value spelling with no citation, because nothing has
    // been read. Its arm takes no citation at all, so writing one does not
    // compile and omitting one on any other spelling does not either.
    (@absent unexamined, $w:tt, $d:expr, $sub:expr,) => {
        $crate::gff_schema::AbsentDefault::Unexamined($sub)
    };

    // -- child kinds: a nested struct and a list of them --
    (@childty nested, $t:ty) => { ::std::option::Option<$t> };
    (@childty list, $t:ty) => { ::std::vec::Vec<$t> };

    (@childdefault nested) => { ::std::option::Option::None };
    (@childdefault list) => { ::std::vec::Vec::new() };

    (@childgfftype nested) => { $crate::gff_schema::GffType::Struct };
    (@childgfftype list) => { $crate::gff_schema::GffType::List };

    (@childread nested, $t:ty, $root:expr, $label:expr) => {
        match $root.field($label) {
            ::std::option::Option::Some($crate::GffValue::Struct(inner)) => {
                ::std::option::Option::Some(<$t>::read_declared_fields(inner))
            }
            _ => ::std::option::Option::None,
        }
    };
    // A field carrying the wrong type reads as an empty list rather than as an
    // error. `rakata-lint`'s SCHEMA-001 already reports a mistyped field
    // against this same schema, so diagnosing it again here would only stop a
    // caller from opening the file lint is complaining about.
    (@childread list, $t:ty, $root:expr, $label:expr) => {
        match $root.field($label) {
            ::std::option::Option::Some($crate::GffValue::List(items)) => {
                items.iter().map(<$t>::read_declared_fields).collect()
            }
            _ => ::std::vec::Vec::new(),
        }
    };

    // -- how a child struct gets its id --
    //
    // Only the holder can answer. `Equip_ItemList` is the case that settles
    // it: there the id *is* the equip slot, so a child type shared with
    // `ItemList` would have to carry two different answers at once. The
    // keyword reserves room for that second mode; today every declared child
    // takes a constant.
    (@childid constant, $n:tt) => { $n };

    (@childwrite nested, $root:expr, $label:expr, $v:expr, $ik:tt, $ia:tt, $schema:expr) => {
        if let ::std::option::Option::Some(child) = &$v {
            let mut inner = $crate::GffStruct::new($crate::gff_view!(@childid $ik, $ia));
            child.write_declared_fields(&mut inner);
            $crate::gff::upsert_field(
                $root,
                $label,
                $crate::GffValue::Struct(::std::boxed::Box::new(inner)),
            );
        }
    };
    // A list's own omission is the empty one, since a container has no
    // audited constant to compare against.
    (@childwrite list, $root:expr, $label:expr, $v:expr, $ik:tt, $ia:tt, $schema:expr) => {
        $crate::gff::upsert_unless_empty(
            $root,
            $schema,
            $label,
            $v.iter()
                .map(|child| {
                    let mut element =
                        $crate::GffStruct::new($crate::gff_view!(@childid $ik, $ia));
                    child.write_declared_fields(&mut element);
                    element
                })
                .collect(),
        );
    };

    // -- the entry point, for a view whose every field the macro can emit --
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $(#[$fmeta:meta])*
                $field:ident : $width:tt $label:literal,
                life $lifekind:ident $($lifewhy:literal)?,
                $kind:ident $default:expr $(, $cite:literal)?
                $(, required $required:literal)?
                $(, constraint $constraint:expr)?
                $(, omit $omitwhen:ident, $omitfiles:literal)?;
            )*
        }
    ) => {
        $crate::gff_view! {
            $(#[$meta])*
            $vis struct $name {
                $(
                    $(#[$fmeta])*
                    $field : $width $label,
                    life $lifekind $($lifewhy)?,
                    $kind $default $(, $cite)?
                    $(, required $required)?
                    $(, constraint $constraint)?
                    $(, omit $omitwhen, $omitfiles)?;
                )*
            }
            children {}
            schema only {}
            beyond the macro {}
        }
    };

    // -- and for one carrying fields it cannot --
    //
    // `beyond the macro` holds what no width describes: a nested struct, a
    // default chained off a sibling, a decoded blob. The macro puts them in
    // the struct and in `Default` and stops there, so their reader, writer and
    // schema entry are hand-written. Nothing about them is declared twice
    // here, which is the point: an escape hatch that also restated the label
    // would be the duplication coming back.
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $(
                $(#[$fmeta:meta])*
                $field:ident : $width:tt $label:literal,
                life $lifekind:ident $($lifewhy:literal)?,
                $kind:ident $default:expr $(, $cite:literal)?
                $(, required $required:literal)?
                $(, constraint $constraint:expr)?
                $(, omit $omitwhen:ident, $omitfiles:literal)?;
            )*
        }
        children {
            $(
                $(#[$cmeta:meta])*
                $cfield:ident : $ckind:tt $cty:ty = $clabel:literal,
                life $clifekind:ident $($clifewhy:literal)?,
                absent $ccite:literal,
                id $cidkind:ident $cid:tt;
            )*
        }
        schema only {
            $(
                $sowidth:tt $solabel:literal,
                life $solifekind:ident $($solifewhy:literal)?,
                $sokind:ident $sodefault:expr $(, $socite:literal)?;
            )*
        }
        beyond the macro {
            $(
                $(#[$hmeta:meta])*
                $hfield:ident : $hty:ty = $hdefault:expr,
                schema $hschema:expr;
            )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        $vis struct $name {
            $(
                $(#[$fmeta])*
                pub $field: $crate::gff_view!(@ty $width),
            )*
            $(
                $(#[$cmeta])*
                pub $cfield: $crate::gff_view!(@childty $ckind, $cty),
            )*
            $(
                $(#[$hmeta])*
                pub $hfield: $hty,
            )*
        }

        impl ::std::default::Default for $name {
            /// What the engine holds for a file omitting every label.
            ///
            /// Generated from the same absent-values the schema declares, so
            /// correcting one moves this with it. Never derived: a derive
            /// would be Rust's zeroes, which agree with the audit only by
            /// coincidence and stop agreeing the moment a value is corrected.
            fn default() -> Self {
                Self {
                    $( $field: $crate::gff_view!(@owned $width, $default), )*
                    $( $cfield: $crate::gff_view!(@childdefault $ckind), )*
                    $( $hfield: $hdefault, )*
                }
            }
        }

        impl $name {
            /// Reads every declared field, substituting the engine's own
            /// absent-value where the file omits one.
            pub fn read_declared_fields(root: &$crate::GffStruct) -> Self {
                Self {
                    $(
                        $field: $crate::gff_view!(@readfield $width, root, $label, $default),
                    )*
                    $(
                        $cfield: $crate::gff_view!(@childread $ckind, $cty, root, $clabel),
                    )*
                    $( $hfield: $hdefault, )*
                }
            }

            /// Writes every declared field, omitting the ones this view's
            /// schema says it stops emitting at the engine's own default.
            ///
            /// A field whose entry declares no omission is written whatever
            /// it holds, so the fail-safe direction is the default and a
            /// missing opt-in costs a redundant field rather than a value.
            pub fn write_declared_fields(&self, root: &mut $crate::GffStruct) {
                $(
                    $crate::gff_view!(
                        @writefield $width, root, Self::DECLARED_SCHEMA, $label, self.$field
                    );
                )*
                $(
                    $crate::gff_view!(
                        @childwrite $ckind, root, $clabel, self.$cfield, $cidkind, $cid,
                        Self::DECLARED_SCHEMA
                    );
                )*
            }

            /// Every schema entry this view declares.
            ///
            /// A `const` rather than a `static` so a nested field's `children`
            /// can name it: a static cannot be read from a const context, and
            /// a schema entry pointing at a child type has to be.
            pub const DECLARED_SCHEMA: &'static [$crate::gff_schema::FieldSchema] = &[
                    $(
                        $crate::gff_schema::FieldSchema {
                            label: $label,
                            expected_type: $crate::gff_view!(@gfftype $width),
                            life: $crate::gff_view!(@life $lifekind, $($lifewhy)?),
                            required: $crate::gff_view!(@required $($required)?),
                            absent: $crate::gff_view!(
                                @absent $kind, $width, $default,
                                $crate::gff_view!(@substitute $width, $default),
                                $($cite)?
                            ),
                            children: None,
                            constraint: $crate::gff_view!(@constraint $($constraint)?),
                            omit_at_default: $crate::gff_view!(@omit $($omitwhen, $omitfiles)?),
                        },
                    )*
                    $(
                        $crate::gff_schema::FieldSchema {
                            label: $clabel,
                            expected_type: $crate::gff_view!(@childgfftype $ckind),
                            life: $crate::gff_view!(@life $clifekind, $($clifewhy)?),
                            required: false,
                            absent: $crate::gff_schema::AbsentDefault::NotAConstant(
                                $crate::gff_schema::DocCitation::new($ccite),
                                // An `Option` or a `Vec` says "absent" in the
                                // model, so nothing derives a value here.
                                $crate::gff_schema::ReaderSubstitute::NotDerived,
                            ),
                            children: ::std::option::Option::Some(<$cty>::DECLARED_SCHEMA),
                            constraint: None,
                            omit_at_default: None,
                        },
                    )*
                    $(
                        $crate::gff_schema::FieldSchema {
                            label: $solabel,
                            expected_type: $crate::gff_view!(@gfftype $sowidth),
                            life: $crate::gff_view!(@life $solifekind, $($solifewhy)?),
                            required: false,
                            absent: $crate::gff_view!(
                                @absent $sokind, $sowidth, $sodefault,
                                $crate::gff_schema::ReaderSubstitute::NotDerived,
                                $($socite)?
                            ),
                            children: None,
                            constraint: None,
                            omit_at_default: None,
                        },
                    )*
                    $( $hschema, )*
                ];

            /// Every schema entry this view declares.
            pub const fn declared_schema() -> &'static [$crate::gff_schema::FieldSchema] {
                Self::DECLARED_SCHEMA
            }
        }
    };
}

/// `ResRef` lives in `rakata-core`, which the macro cannot name from a caller
/// that has not imported it, so the path is spelled here once.
#[doc(hidden)]
#[macro_export]
macro_rules! __gff_view_resref {
    () => {
        ::rakata_core::ResRef
    };
}

/// Builds a `ResRef` from a declared literal, rejecting an invalid one at
/// compile time rather than substituting a blank.
#[doc(hidden)]
#[macro_export]
macro_rules! __gff_view_resref_from {
    ("") => {
        ::rakata_core::ResRef::blank()
    };
    ($d:expr) => {
        const {
            match ::rakata_core::ResRef::const_new($d) {
                Ok(value) => value,
                Err(_) => panic!("a declared resref default is not a valid resref"),
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use crate::gff_schema::{
        gff_value_type, AbsentDefault, DefaultValue, FieldConstraint, FieldLife, ReaderSubstitute,
    };
    use crate::{GffLocalizedString, GffStruct, GffValue};

    gff_view! {
        /// A child type, standing in for a nested struct and a list element.
        pub struct ProbeChild {
            /// The only declared field a child needs to prove the plumbing.
            tag: text "PROBETAG",
            life live "savenfo.md: read by the list menu on every slot",
            stamped "", "savenfo.md: read with an empty-string default";
        }
    }

    gff_view! {
        /// A slice of `savenfo.res`, standing in for a real view.
        pub struct ProbeView {
            /// Absent means the engine's substitute, not an empty string.
            save_name: text "SAVEGAMENAME",
            life live "savenfo.md: read by the list menu on every slot",
            stamped "Old Save Game", "savenfo.md: a genuinely absent label assigns the literal";

            /// A literal-zero read.
            time_played: u32 "TIMEPLAYED",
            life live "savenfo.md: read by the list menu on every slot",
            stamped 0, "savenfo.md: read with a literal zero default";

            /// A pure skip onto the constructed value.
            gameplay_hint: u8 "GAMEPLAYHINT",
            life live "savenfo.md: read by the list menu on every slot",
            constructed 0, "savenfo.md: a pure skip, read with the destination member as its default";

            /// A value that is ours rather than the engine's.
            live1: text "LIVE1",
            life live "savenfo.md: read only when LIVECONTENT is non-zero",
            unanswered "", "savenfo.md: what the read substitutes is unresolved";

            /// A resref width.
            portrait0: resref "PORTRAIT0",
            life live "savenfo.md: read by the list menu on every slot",
            stamped "", "savenfo.md: each portrait slot defaults to an empty ResRef";

            /// A sixteen-bit width.
            time_minute: u16 "TIME_MINUTE",
            life live "savenfo.md: part of the world-clock snapshot",
            stamped 0, "savenfo.md: read with a literal zero default";

            /// A signed width.
            credits: i32 "CREDITS",
            life live "savenfo.md: folded in by UpdateStatus",
            constructed 0, "savenfo.md: a pure skip onto the constructor zeroing";

            /// A substituted value at a non-text width, so the shape is not
            /// only ever exercised on one.
            probe_substituted_u8: u8 "PROBEU8",
            life live "savenfo.md: read by the list menu on every slot",
            notaconstant 0, "savenfo.md: no constant established for this label";

            /// A constructed value at a resref width.
            probe_constructed_resref: resref "PROBERES",
            life live "savenfo.md: read by the list menu on every slot",
            constructed "", "savenfo.md: a pure skip onto an empty ResRef";

            /// A float width, at a non-zero default so a zeroed struct would
            /// not pass for the declared one.
            probe_float: f32 "PROBEFLT",
            life live "savenfo.md: read by the list menu on every slot",
            stamped 1.0, "savenfo.md: read with a literal default";

            /// A blob width. Its default is a byte string, which is the
            /// shape no scalar variant could hold.
            probe_void: void "PROBEVOID",
            life live "savenfo.md: read by the list menu on every slot",
            stamped b"\x00\x00\x00\x00\x00\x00", "savenfo.md: six zero bytes are copied in";

            /// Legitimate content the engine never reads.
            probe_readonly_dead: u8 "PROBEDEADR",
            life readonlydead "the engine takes this from the blueprint and ignores the instance copy",
            stamped 0, "savenfo.md: read with a literal zero default";

            /// Content the engine writes and never reads back.
            probe_writeonly_dead: u8 "PROBEDEADW",
            life writeonlydead "the writer emits it and no read path consults it",
            stamped 0, "savenfo.md: read with a literal zero default";

            /// Liveness nobody has established.
            probe_unexamined_life: u8 "PROBEUNEX",
            life unexamined,
            stamped 0, "savenfo.md: read with a literal zero default";

            /// A label the engine expects to be there.
            probe_required: u16 "PROBEREQ",
            life live "savenfo.md: read by the list menu on every slot",
            stamped 0, "savenfo.md: read with a literal zero default",
            required true;

            /// A label with a declared range.
            probe_constrained: i32 "PROBECON",
            life live "savenfo.md: read by the list menu on every slot",
            stamped 0, "savenfo.md: read with a literal zero default",
            constraint FieldConstraint::RangeInt(0, 100);

            /// A signed byte, at a non-zero default.
            probe_i8: i8 "PROBEI8",
            life live "savenfo.md: read by the list menu on every slot",
            stamped -3, "savenfo.md: read with a literal default";

            /// A signed sixteen-bit width.
            probe_i16: i16 "PROBEI16",
            life live "savenfo.md: read by the list menu on every slot",
            stamped -300, "savenfo.md: read with a literal default";

            /// A sixty-four-bit width.
            probe_u64: u64 "PROBEU64",
            life live "savenfo.md: read by the list menu on every slot",
            stamped 0, "savenfo.md: read with a literal zero default";

            /// A position vector.
            probe_vector3: vector3 "PROBEVEC3",
            life live "savenfo.md: read by the list menu on every slot",
            stamped [0.0, 0.0, 0.0], "savenfo.md: read with a zero vector default";

            /// An orientation quaternion.
            probe_vector4: vector4 "PROBEVEC4",
            life live "savenfo.md: read by the list menu on every slot",
            stamped [0.0, 0.0, 0.0, 1.0], "savenfo.md: read with an identity default";

            /// A label the view stops emitting at its default, so the
            /// generated writer's omit branch is exercised rather than only
            /// its fall-through.
            probe_omitted: u8 "PROBEOMIT",
            life live "savenfo.md: read by the list menu on every slot",
            stamped 0, "savenfo.md: read with a literal zero default",
            omit AuditedConstant, 1234;

            /// A flag, whose model type is not a GFF type at all: the file
            /// holds a `BYTE` and the model holds a `bool`.
            probe_flag: bool "PROBEFLAG",
            life live "savenfo.md: read by the list menu on every slot",
            stamped true, "savenfo.md: read with a literal default of one";

            /// The same width at the other default, so the branch that turns
            /// a flag into its byte is exercised both ways.
            probe_flag_off: bool "PROBEFLAGO",
            life live "savenfo.md: read by the list menu on every slot",
            stamped false, "savenfo.md: read with a literal default of zero";

            /// A presence rather than a value, at a valued finding. The
            /// schema still records what the engine holds; the model records
            /// only whether the file carried it.
            probe_opt_u8: opt_u8 "PROBEOPTU8",
            life live "savenfo.md: read by the list menu on every slot",
            stamped 3, "savenfo.md: read with a literal default";

            /// Each `option` width also at a value-less finding, because the
            /// substitute slot only exists there. A valued finding never
            /// reaches `@substitute`, so putting all three at valued kinds
            /// would leave the arms that matter unexercised.
            probe_opt_u8_nc: opt_u8 "PROBEOPTU8N",
            life live "savenfo.md: read by the list menu on every slot",
            notaconstant 0, "savenfo.md: written behind its own presence flag";

            probe_opt_u16: opt_u16 "PROBEOPTU16",
            life live "savenfo.md: read by the list menu on every slot",
            unanswered 0, "savenfo.md: the trace is silent on this label";

            probe_opt_bool: opt_bool "PROBEOPTB",
            life live "savenfo.md: read by the list menu on every slot",
            notaconstant true, "savenfo.md: written behind its own presence flag";

            /// A flag the file holds as a `WORD`, which is one field in the
            /// fourteen and would otherwise surface at whichever view it
            /// lives in.
            probe_flag_word: bool16 "PROBEFLAGW",
            life live "savenfo.md: read by the list menu on every slot",
            stamped true, "savenfo.md: read with a literal default of one";

            /// A localized string. Its only default is the empty one, so the
            /// declaration writes `()` rather than a value.
            probe_locstring: locstring "PROBELOC",
            life live "savenfo.md: read by the list menu on every slot",
            stamped (), "savenfo.md: read against a freshly constructed empty localized string";
        }
        children {
            /// A nested struct, whose id the holder declares.
            nested_child: nested ProbeChild = "PROBENESTED",
            life live "savenfo.md: read by the autosave continuation path",
            absent "savenfo.md: an absent struct skips the nested read entirely",
            id constant 0;

            /// A list of them, whose elements carry a non-zero id so a
            /// hard-coded zero would not pass.
            list_child: list ProbeChild = "PROBELIST",
            life live "savenfo.md: read by the autosave continuation path",
            absent "savenfo.md: an absent list leaves the destination empty",
            id constant 7;
        }
        schema only {
            u8 "PROBESONLY",
            life live "savenfo.md: read by the list menu on every slot",
            notaconstant (), "savenfo.md: what the engine holds is a function of a sibling";

            u8 "PROBEUNDEF",
            life live "savenfo.md: read by the list menu on every slot",
            undefined (), "savenfo.md: the allocator does not zero what it hands out, so an absent field leaves whatever the heap held";

            u8 "PROBEUNANS",
            life live "savenfo.md: read by the list menu on every slot",
            unanswered (), "savenfo.md: the page was read and does not say what the engine holds here";

            u8 "PROBEABSUNEX",
            life unexamined,
            unexamined ();
        }
        beyond the macro {}
    }

    /// One `ProbeView` with every field distinct from its default, so a
    /// template that dropped a field would not read back equal.
    fn populated_probe() -> ProbeView {
        ProbeView {
            save_name: "named".to_owned(),
            time_played: 11,
            gameplay_hint: 2,
            live1: "live".to_owned(),
            portrait0: ::rakata_core::ResRef::new("po_pmhc4").expect("valid"),
            time_minute: 3,
            credits: -4,
            probe_substituted_u8: 5,
            probe_constructed_resref: ::rakata_core::ResRef::new("p_bastila").expect("valid"),
            probe_float: 2.5,
            probe_void: vec![1, 2, 3],
            probe_readonly_dead: 1,
            probe_writeonly_dead: 2,
            probe_unexamined_life: 3,
            probe_required: 4,
            probe_constrained: 5,
            probe_i8: -6,
            probe_i16: -700,
            probe_u64: 8,
            probe_vector3: [1.0, 2.0, 3.0],
            probe_vector4: [4.0, 5.0, 6.0, 7.0],
            probe_omitted: 0,
            probe_flag: false,
            probe_flag_off: true,
            probe_flag_word: false,
            probe_opt_u8: Some(3),
            probe_opt_u8_nc: None,
            probe_opt_u16: Some(5),
            probe_opt_bool: None,
            probe_locstring: GffLocalizedString::default(),
            nested_child: Some(ProbeChild {
                tag: "nested".to_owned(),
            }),
            list_child: vec![
                ProbeChild {
                    tag: "first".to_owned(),
                },
                ProbeChild {
                    tag: "second".to_owned(),
                },
            ],
        }
    }

    /// Every width the macro knows, against every absent kind it emits.
    ///
    /// The template is the one place a defect reaches every view at once, so
    /// the probe covers the matrix rather than one cell of it. It cannot
    /// cover the real views' data, which is the point: this is about the
    /// shape the macro emits.
    #[test]
    fn every_width_and_kind_survives_a_round_trip() {
        let view = populated_probe();
        let mut root = GffStruct::new(-1);
        view.write_declared_fields(&mut root);
        assert_eq!(ProbeView::read_declared_fields(&root), view);

        // And the whole matrix reaches the schema with the right shape.
        assert_eq!(ProbeView::declared_schema().len(), 36);
        for entry in ProbeView::declared_schema() {
            // The axis's own invariant: every spelling but `Unexamined` says
            // where somebody looked.
            if matches!(entry.absent, AbsentDefault::Unexamined(_)) {
                continue;
            }
            assert!(entry.absent.citation().is_some(), "{}", entry.label);
        }
    }

    #[test]
    fn the_generated_default_is_what_reading_an_empty_struct_gives() {
        // One declaration drives both sides, so this cannot disagree. It is
        // the property the hand-written views needed a guard for, holding by
        // construction instead.
        assert_eq!(
            ProbeView::read_declared_fields(&GffStruct::new(-1)),
            ProbeView::default()
        );
        assert_eq!(ProbeView::default().save_name, "Old Save Game");
    }

    #[test]
    fn one_literal_reaches_the_schema_the_reader_and_the_default() {
        let entry = |label| {
            ProbeView::declared_schema()
                .iter()
                .find(|f| f.label == label)
                .expect("declared")
        };
        assert_eq!(
            entry("SAVEGAMENAME").absent.substitute(),
            Some(DefaultValue::Text("Old Save Game"))
        );
        assert!(matches!(
            entry("GAMEPLAYHINT").absent,
            AbsentDefault::Constructed(..)
        ));

        // Our own value is readable and stays invisible to the omit rule,
        // which reaches defaults through `value()`.
        assert_eq!(
            entry("PROBEVOID").absent.substitute(),
            Some(DefaultValue::Binary(&[0, 0, 0, 0, 0, 0]))
        );
        assert_eq!(
            entry("PROBEFLT").absent.substitute(),
            Some(DefaultValue::Single(1.0))
        );

        assert_eq!(entry("LIVE1").absent.value(), None);
        assert_eq!(
            entry("LIVE1").absent.substitute(),
            Some(DefaultValue::Text(""))
        );
    }

    /// The declared id reaches the bytes, and it is the holder's rather than
    /// the child type's.
    ///
    /// Both children are the same type, so a child-owned id could not tell
    /// them apart. The two declarations name different constants, which is
    /// the arrangement `Equip_ItemList` and `ItemList` are in.
    #[test]
    fn a_child_struct_carries_the_id_its_holder_declares() {
        let view = ProbeView {
            nested_child: Some(ProbeChild {
                tag: "nested".to_owned(),
            }),
            list_child: vec![ProbeChild {
                tag: "element".to_owned(),
            }],
            ..ProbeView::default()
        };
        let mut root = GffStruct::new(-1);
        view.write_declared_fields(&mut root);

        let Some(GffValue::Struct(nested)) = root.field("PROBENESTED") else {
            panic!("the nested struct was not written");
        };
        assert_eq!(nested.struct_id, 0);

        let Some(GffValue::List(items)) = root.field("PROBELIST") else {
            panic!("the list was not written");
        };
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].struct_id, 7);
    }

    /// All four liveness spellings reach the schema, and `unexamined` is
    /// the only one that takes no argument.
    ///
    /// Asserting only that `live` works would pass against a macro that
    /// emitted `Live` for every spelling, which is the failure the axis was
    /// split to prevent.
    #[test]
    fn every_liveness_spelling_reaches_the_schema() {
        let entry = |label| {
            ProbeView::declared_schema()
                .iter()
                .find(|f| f.label == label)
                .expect("declared")
        };
        assert!(matches!(entry("SAVEGAMENAME").life, FieldLife::Live(_)));
        assert!(matches!(
            entry("PROBEDEADR").life,
            FieldLife::ReadOnlyDead(_)
        ));
        assert!(matches!(
            entry("PROBEDEADW").life,
            FieldLife::WriteOnlyDead(_)
        ));
        assert!(matches!(entry("PROBEUNEX").life, FieldLife::Unexamined));
    }

    /// The two optional clauses reach the entry, and a field without them
    /// still lands on the unrequired, unconstrained default.
    #[test]
    fn the_optional_clauses_are_optional_and_reach_the_entry() {
        let entry = |label| {
            ProbeView::declared_schema()
                .iter()
                .find(|f| f.label == label)
                .expect("declared")
        };
        assert!(entry("PROBEREQ").required);
        assert_eq!(entry("PROBEREQ").constraint, None);
        assert_eq!(
            entry("PROBECON").constraint,
            Some(FieldConstraint::RangeInt(0, 100))
        );
        assert!(!entry("PROBECON").required);

        // A declaration carrying neither, so the absence is exercised too.
        assert!(!entry("SAVEGAMENAME").required);
        assert_eq!(entry("SAVEGAMENAME").constraint, None);
    }

    /// Every width writes the encoding its schema entry declares.
    ///
    /// The round trip cannot see this. `get_i16` accepts an `Int32`, so a
    /// width whose writer emitted the wrong encoding still reads back equal
    /// and the test passes; confirmed by making `@value i16` emit `Int32` and
    /// watching the round trip stay green. The width dispatch is six parallel
    /// arm families and nothing else makes them agree.
    #[test]
    fn every_width_writes_the_encoding_its_entry_declares() {
        let view = populated_probe();
        let mut root = GffStruct::new(-1);
        view.write_declared_fields(&mut root);

        let mut unwritten = Vec::new();
        for entry in ProbeView::declared_schema() {
            let Some(value) = root.field(entry.label) else {
                unwritten.push(entry.label);
                continue;
            };
            assert_eq!(
                gff_value_type(value),
                entry.expected_type,
                "{} was written at the wrong width",
                entry.label
            );
        }

        // Naming them rather than counting them, so the check fails both ways:
        // a declared field the writer skipped shows up here, and a schema-only
        // label the writer emitted disappears from it.
        assert_eq!(
            unwritten,
            [
                "PROBEOMIT",
                "PROBEOPTU8N",
                "PROBEOPTB",
                "PROBESONLY",
                "PROBEUNDEF",
                "PROBEUNANS",
                "PROBEABSUNEX"
            ],
            "the unwritten labels are not exactly the schema-only ones plus the omitted one"
        );
    }

    /// An `option` field models presence: absent stays absent through a
    /// round trip, and its entry never carries a substitute.
    ///
    /// The absent half is the one that matters. Collapsing it to a value
    /// would make a field the file never carried reappear on write, which is
    /// why the width exists at all.
    #[test]
    fn an_option_field_preserves_absence_and_derives_nothing() {
        let entry = |label| {
            ProbeView::declared_schema()
                .iter()
                .find(|f| f.label == label)
                .expect("declared")
        };

        // The schema still records the engine's own finding.
        assert_eq!(
            entry("PROBEOPTU8").absent.value(),
            Some(DefaultValue::UInt8(3))
        );
        // And no `option` width derives anything, at every value-less
        // finding, which is the only place a substitute can live. One width
        // checked here would leave the other two arms unexercised.
        for label in ["PROBEOPTU8N", "PROBEOPTU16", "PROBEOPTB"] {
            assert_eq!(entry(label).absent.substitute(), None, "{label}");
        }
        assert!(matches!(
            entry("PROBEOPTB").absent,
            AbsentDefault::NotAConstant(_, ReaderSubstitute::NotDerived)
        ));

        // Absent in, absent out.
        assert_eq!(ProbeView::default().probe_opt_u8, None);
        let mut root = GffStruct::new(-1);
        ProbeView::default().write_declared_fields(&mut root);
        assert!(root.field("PROBEOPTU8").is_none());

        // Present in, present out, and the value survives.
        let present = ProbeView {
            probe_opt_u8: Some(7),
            ..ProbeView::default()
        };
        let mut root = GffStruct::new(-1);
        present.write_declared_fields(&mut root);
        assert_eq!(root.field("PROBEOPTU8"), Some(&GffValue::UInt8(7)));
        assert_eq!(ProbeView::read_declared_fields(&root).probe_opt_u8, Some(7));
    }

    /// A declared field whose entry opts into omission is dropped at its
    /// default and written at anything else.
    ///
    /// Both directions, because a writer that always dropped it and one that
    /// never did would each pass a single-value check.
    #[test]
    fn a_declared_field_is_omitted_only_at_its_declared_default() {
        let at_default = ProbeView::default();
        let mut root = GffStruct::new(-1);
        at_default.write_declared_fields(&mut root);
        assert!(
            root.field("PROBEOMIT").is_none(),
            "a value equal to the declared default should not be written"
        );

        let off_default = ProbeView {
            probe_omitted: 9,
            ..ProbeView::default()
        };
        let mut root = GffStruct::new(-1);
        off_default.write_declared_fields(&mut root);
        assert_eq!(root.field("PROBEOMIT"), Some(&GffValue::UInt8(9)));

        // And a declared field with no opt-in is written at its default, so
        // the omission is the exception rather than the rule.
        assert!(root.field("PROBEU64").is_some());
    }

    /// The four value-less absent spellings reach the schema, and only the
    /// one that makes no claim is left without a citation.
    #[test]
    fn the_valueless_absent_spellings_reach_the_schema() {
        let entry = |label| {
            ProbeView::declared_schema()
                .iter()
                .find(|f| f.label == label)
                .expect("declared")
        };
        assert!(matches!(
            entry("PROBESONLY").absent,
            AbsentDefault::NotAConstant(_, _)
        ));
        assert!(matches!(
            entry("PROBEUNDEF").absent,
            AbsentDefault::Undefined(_, _)
        ));
        assert!(matches!(
            entry("PROBEUNANS").absent,
            AbsentDefault::Unanswered(_, _)
        ));
        assert!(matches!(
            entry("PROBEABSUNEX").absent,
            AbsentDefault::Unexamined(_)
        ));

        // None of them offers a value, in either accessor, so neither the
        // omit rule nor a reader can reach one.
        for label in ["PROBESONLY", "PROBEUNDEF", "PROBEUNANS", "PROBEABSUNEX"] {
            assert_eq!(entry(label).absent.value(), None, "{label}");
            assert_eq!(entry(label).absent.substitute(), None, "{label}");
        }

        // Three of the four say where somebody looked; the fourth is the only
        // one that has not been looked at.
        assert!(entry("PROBEUNANS").absent.citation().is_some());
        assert!(entry("PROBEABSUNEX").absent.citation().is_none());
    }

    /// A default at a non-scalar width reaches the schema at that width.
    ///
    /// The two vectors and the localized string are the widths whose default
    /// is not one number, so a template that dropped the value would still
    /// pass the round trip.
    #[test]
    fn the_wide_defaults_reach_the_schema_at_their_own_width() {
        let entry = |label| {
            ProbeView::declared_schema()
                .iter()
                .find(|f| f.label == label)
                .expect("declared")
        };
        assert_eq!(
            entry("PROBEVEC4").absent.substitute(),
            Some(DefaultValue::Vector4([0.0, 0.0, 0.0, 1.0]))
        );
        assert_eq!(
            entry("PROBEVEC3").absent.substitute(),
            Some(DefaultValue::Vector3([0.0, 0.0, 0.0]))
        );
        assert_eq!(
            entry("PROBELOC").absent.substitute(),
            Some(DefaultValue::EmptyLocalizedString)
        );
        assert_eq!(
            entry("PROBEI8").absent.substitute(),
            Some(DefaultValue::Int8(-3))
        );

        // A flag's schema records the byte the file holds, at both values,
        // while the declaration and the model field read as a `bool`.
        assert_eq!(
            entry("PROBEFLAG").absent.substitute(),
            Some(DefaultValue::UInt8(1))
        );
        assert_eq!(
            entry("PROBEFLAGO").absent.substitute(),
            Some(DefaultValue::UInt8(0))
        );
        assert!(ProbeView::default().probe_flag);
        assert!(!ProbeView::default().probe_flag_off);

        // Each default matches a value of its own width, which is what a
        // schema-side guard would ask.
        for (label, value) in [
            ("PROBEI8", GffValue::Int8(-3)),
            ("PROBEI16", GffValue::Int16(-300)),
            ("PROBEU64", GffValue::UInt64(0)),
            ("PROBEVEC3", GffValue::Vector3([0.0, 0.0, 0.0])),
            ("PROBEVEC4", GffValue::Vector4([0.0, 0.0, 0.0, 1.0])),
            ("PROBEFLAG", GffValue::UInt8(1)),
            ("PROBEFLAGO", GffValue::UInt8(0)),
            ("PROBEFLAGW", GffValue::UInt16(1)),
        ] {
            let absent = entry(label).absent;
            let declared = absent.substitute().expect("a stamped default");
            assert!(declared.matches(&value), "{label}");
            assert_eq!(declared.gff_type(), entry(label).expected_type, "{label}");
        }
    }

    /// A child's declaration reaches the holder's schema entry.
    #[test]
    fn a_child_entry_carries_the_child_types_own_schema() {
        let entry = ProbeView::declared_schema()
            .iter()
            .find(|f| f.label == "PROBELIST")
            .expect("declared");
        let children = entry.children.expect("a child entry carries a schema");
        assert!(::std::ptr::eq(children, ProbeChild::declared_schema()));
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].label, "PROBETAG");
    }

    #[test]
    fn a_round_trip_over_generated_fields_cannot_be_asymmetric() {
        let view = ProbeView {
            save_name: "Before Malak".to_owned(),
            time_played: 3111,
            ..ProbeView::default()
        };
        let mut root = GffStruct::new(-1);
        view.write_declared_fields(&mut root);
        assert_eq!(ProbeView::read_declared_fields(&root), view);
    }
}
