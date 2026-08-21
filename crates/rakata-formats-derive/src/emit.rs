//! Turning the seven facts into a reader, a writer, a schema and a `Default`.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Error, Fields, Result};

use crate::field::{Absent, Declared, Member, Scalar, SchemaOnly, Shape};

/// The literal an absent-value declaration carries, as a `DefaultValue`.
///
/// A localized string is the one width with nothing to write: the engine's
/// only default for one is the empty one, so a declaration that spelled it
/// would be carrying no information.
fn default_value(
    scalar: &Scalar,
    value: Option<&syn::Expr>,
    span: proc_macro2::Span,
) -> Result<TokenStream> {
    if scalar.default_value == "EmptyLocalizedString" {
        return Ok(quote!(
            ::rakata_formats::gff_schema::DefaultValue::EmptyLocalizedString
        ));
    }
    let value = value.ok_or_else(|| {
        Error::new(
            span,
            "this absent-value kind carries the engine's own value, so the declaration needs it",
        )
    })?;
    let variant = format_ident!("{}", scalar.default_value);
    Ok(match scalar.gff_type {
        // A flag is a byte on disk and a `bool` in the model, so the schema
        // records the byte while the declaration reads as the flag it is.
        "UInt8" | "UInt16" if scalar.rust == "bool" => {
            quote!(::rakata_formats::gff_schema::DefaultValue::#variant(if #value { 1 } else { 0 }))
        }
        _ => quote!(::rakata_formats::gff_schema::DefaultValue::#variant(#value)),
    })
}

/// The same literal as a live value, for the reader's fallback and `Default`.
fn owned(
    scalar: &Scalar,
    value: Option<&syn::Expr>,
    span: proc_macro2::Span,
) -> Result<TokenStream> {
    if scalar.default_value == "EmptyLocalizedString" {
        return Ok(quote!(
            <::rakata_formats::GffLocalizedString as ::std::default::Default>::default()
        ));
    }
    let value = value
        .ok_or_else(|| Error::new(span, "this field's reader needs a value to fall back to"))?;
    Ok(match scalar.rust {
        "String" => quote!(::std::string::String::from(#value)),
        "ResRef" => quote!(const { ::rakata_formats::derive_support::resref_default(#value) }),
        "Vec<u8>" => quote!(<[u8]>::to_vec(#value)),
        _ => quote!(#value),
    })
}

/// Reads one scalar out of the container.
fn getter(scalar: &Scalar, label: &TokenStream) -> TokenStream {
    match scalar.gff_type {
        // The two vector widths have no `get_*` helper, because nothing else
        // wanted one.
        "Vector3" | "Vector4" => {
            let variant = format_ident!("{}", scalar.value);
            quote! {
                match root.field(#label) {
                    ::std::option::Option::Some(::rakata_formats::GffValue::#variant(v)) => {
                        ::std::option::Option::Some(*v)
                    }
                    _ => ::std::option::Option::None,
                }
            }
        }
        _ => {
            let name = format_ident!("{}", scalar.getter);
            match scalar.rust {
                "Vec<u8>" => quote!(::rakata_formats::gff::#name(root, #label).map(<[u8]>::to_vec)),
                "GffLocalizedString" => {
                    quote!(::rakata_formats::gff::#name(root, #label).cloned())
                }
                _ => quote!(::rakata_formats::gff::#name(root, #label)),
            }
        }
    }
}

/// Builds the `GffValue` a writer emits for one scalar.
fn gff_value(scalar: &Scalar, expr: TokenStream) -> TokenStream {
    let variant = format_ident!("{}", scalar.value);
    match scalar.rust {
        "String" | "GffLocalizedString" | "Vec<u8>" => {
            quote!(::rakata_formats::GffValue::#variant(::std::clone::Clone::clone(&#expr)))
        }
        "bool" if scalar.gff_type == "UInt16" => {
            quote!(::rakata_formats::GffValue::#variant(u16::from(#expr)))
        }
        "bool" => quote!(::rakata_formats::GffValue::#variant(u8::from(#expr))),
        _ => quote!(::rakata_formats::GffValue::#variant(#expr)),
    }
}

/// What `Default` and a hand-written field's seed hold.
fn default_expression(field: &Declared) -> Result<TokenStream> {
    let span = field.label.span();
    Ok(match &field.shape {
        Shape::Scalar(scalar) => owned(scalar, field.absent.value.as_ref(), span)?,
        Shape::OptionalScalar(_) | Shape::Nested { .. } => quote!(::std::option::Option::None),
        Shape::List { .. } => quote!(::std::vec::Vec::new()),
        Shape::Manual { .. } => match &field.manual_default {
            Some(value) => quote!(#value),
            None => quote!(::std::default::Default::default()),
        },
    })
}

fn read_expression(field: &Declared) -> Result<TokenStream> {
    let label = {
        let literal = &field.label;
        quote!(#literal)
    };
    Ok(match &field.shape {
        Shape::Scalar(scalar) => {
            let read = getter(scalar, &label);
            let fallback = owned(scalar, field.absent.value.as_ref(), field.label.span())?;
            quote!(#read.unwrap_or_else(|| #fallback))
        }
        // The absence is the value, so there is nothing to fall back to.
        Shape::OptionalScalar(scalar) => getter(scalar, &label),
        Shape::Nested { element, .. } => quote! {
            match root.field(#label) {
                ::std::option::Option::Some(::rakata_formats::GffValue::Struct(inner)) => {
                    ::std::option::Option::Some(<#element>::read_declared_fields(inner))
                }
                _ => ::std::option::Option::None,
            }
        },
        Shape::List { element, .. } => quote! {
            match root.field(#label) {
                ::std::option::Option::Some(::rakata_formats::GffValue::List(items)) => {
                    items.iter().map(<#element>::read_declared_fields).collect()
                }
                _ => ::std::vec::Vec::new(),
            }
        },
        Shape::Manual { .. } => default_expression(field)?,
    })
}

/// The write path takes a built `GffLabel`, so the generated code builds one
/// in a `const` block. A declaration whose label does not fit sixteen bytes or
/// carries a character the format disallows then fails the build at the
/// declaration rather than when that view is first written out.
fn label_token(label: &syn::LitStr) -> TokenStream {
    quote! {
        const { ::rakata_formats::gff::GffLabel::from_static(#label) }
    }
}

fn write_statement(field: &Declared) -> TokenStream {
    let label = label_token(&field.label);
    let ident = &field.ident;
    match &field.shape {
        Shape::Scalar(scalar) => {
            let value = gff_value(scalar, quote!(self.#ident));
            quote! {
                ::rakata_formats::gff::upsert_unless_default(
                    root, Self::DECLARED_SCHEMA, #label, #value,
                );
            }
        }
        // An absent one writes nothing at all, which is the half that makes
        // the round trip hold: a field the file did not carry does not come
        // back.
        Shape::OptionalScalar(scalar) => {
            let value = gff_value(scalar, quote!((*inner)));
            quote! {
                if let ::std::option::Option::Some(inner) = &self.#ident {
                    ::rakata_formats::gff::upsert_unless_default(
                        root, Self::DECLARED_SCHEMA, #label, #value,
                    );
                }
            }
        }
        Shape::Nested { element_id, .. } => quote! {
            if let ::std::option::Option::Some(child) = &self.#ident {
                let mut inner = ::rakata_formats::GffStruct::new(#element_id);
                child.write_declared_fields(&mut inner);
                ::rakata_formats::gff::upsert_field(
                    root, #label, ::rakata_formats::GffValue::Struct(::std::boxed::Box::new(inner)),
                );
            }
        },
        // A list's own omission is the empty one, since a container has no
        // audited constant to compare against.
        Shape::List { element_id, .. } => quote! {
            ::rakata_formats::gff::upsert_unless_empty(
                root,
                Self::DECLARED_SCHEMA,
                #label,
                self.#ident
                    .iter()
                    .map(|child| {
                        let mut element = ::rakata_formats::GffStruct::new(#element_id);
                        child.write_declared_fields(&mut element);
                        element
                    })
                    .collect(),
            );
        },
        Shape::Manual { .. } => quote!(),
    }
}

/// The absent-value axis, and the reader's substitute where the finding has
/// no value of its own.
///
/// The substitute is not declared anywhere. It exists exactly when this
/// derive generates the reader, which makes an invented substitute on a
/// hand-written field unrepresentable rather than discouraged.
fn absent_entry(field: &Declared, generated_reader: bool) -> Result<TokenStream> {
    let Absent { kind, value, why } = &field.absent;
    let span = kind.span();
    let scalar = match &field.shape {
        Shape::Scalar(scalar) | Shape::OptionalScalar(scalar) => Some(*scalar),
        _ => None,
    };

    let substitute = match (generated_reader, scalar, &field.shape) {
        // An `Option` field models presence, so there is no value it produces
        // when the label is absent.
        (_, _, Shape::OptionalScalar(_)) => {
            quote!(::rakata_formats::gff_schema::ReaderSubstitute::NotDerived)
        }
        (true, Some(scalar), _) => {
            let dv = default_value(scalar, value.as_ref(), span)?;
            quote!(::rakata_formats::gff_schema::ReaderSubstitute::Invented(#dv))
        }
        _ => quote!(::rakata_formats::gff_schema::ReaderSubstitute::NotDerived),
    };

    let cite = |why: &Option<syn::LitStr>| -> Result<TokenStream> {
        let why = why.as_ref().ok_or_else(|| {
            Error::new(
                span,
                "this absent-value kind cites the finding it came from",
            )
        })?;
        Ok(quote!(::rakata_formats::gff_schema::DocCitation::new(#why)))
    };

    Ok(match kind.to_string().as_str() {
        "stamped" | "constructed" => {
            let variant = if kind == "stamped" { format_ident!("Stamped") } else { format_ident!("Constructed") };
            // A hand-written field can carry one too. What it cannot carry
            // is a substitute, and those are different questions: `Stamped`
            // and `Constructed` hold the engine's own value and no
            // substitute at all.
            let dv = match (scalar, &field.shape) {
                (Some(scalar), _) => default_value(scalar, value.as_ref(), span)?,
                (None, Shape::Manual { gff_type, .. }) => {
                    manual_default_value(gff_type, value.as_ref(), span)?
                }
                (None, _) => {
                    return Err(Error::new(
                        span,
                        "a container has no literal default, so it cannot carry a valued absent-value",
                    ))
                }
            };
            let why = cite(why)?;
            quote!(::rakata_formats::gff_schema::AbsentDefault::#variant(#dv, #why))
        }
        "not_a_constant" | "undefined" | "unanswered" => {
            let variant = match kind.to_string().as_str() {
                "not_a_constant" => format_ident!("NotAConstant"),
                "undefined" => format_ident!("Undefined"),
                _ => format_ident!("Unanswered"),
            };
            let why = cite(why)?;
            quote!(::rakata_formats::gff_schema::AbsentDefault::#variant(#why, #substitute))
        }
        "unexamined" => {
            if why.is_some() {
                return Err(Error::new(span, "`unexamined` records that nobody looked, so it has nothing to cite"));
            }
            quote!(::rakata_formats::gff_schema::AbsentDefault::Unexamined(#substitute))
        }
        other => {
            return Err(Error::new(
                span,
                format!("`{other}` is not an absent-value kind; expected stamped, constructed, not_a_constant, undefined, unanswered or unexamined"),
            ))
        }
    })
}

fn schema_entry(field: &Declared) -> Result<TokenStream> {
    let label = &field.label;
    let life = &field.life;
    let required = field.required;
    let constraint = &field.constraint;
    let omit = &field.omit;

    let (gff_type, children, generated_reader) = match &field.shape {
        Shape::Scalar(scalar) | Shape::OptionalScalar(scalar) => {
            let name = format_ident!("{}", scalar.gff_type);
            (
                quote!(::rakata_formats::gff_schema::GffType::#name),
                quote!(::std::option::Option::None),
                true,
            )
        }
        Shape::Nested { element, .. } => (
            quote!(::rakata_formats::gff_schema::GffType::Struct),
            quote!(::std::option::Option::Some(<#element>::DECLARED_SCHEMA)),
            false,
        ),
        Shape::List { element, .. } => (
            quote!(::rakata_formats::gff_schema::GffType::List),
            quote!(::std::option::Option::Some(<#element>::DECLARED_SCHEMA)),
            false,
        ),
        Shape::Manual { gff_type, element } => {
            let children = match element {
                Some(ty) => quote!(::std::option::Option::Some(<#ty>::DECLARED_SCHEMA)),
                None => quote!(::std::option::Option::None),
            };
            (gff_type.clone(), children, false)
        }
    };
    let absent = absent_entry(field, generated_reader)?;

    Ok(quote! {
        ::rakata_formats::gff_schema::FieldSchema {
            label: #label,
            expected_type: #gff_type,
            life: #life,
            required: #required,
            absent: #absent,
            children: #children,
            constraint: #constraint,
            omit_at_default: #omit,
        }
    })
}

/// The `DefaultValue` a schema-only entry's literal builds.
///
/// A schema-only label has no Rust field to read the width off, so its
/// declared GFF type picks the variant instead. This is the one place a type
/// is named rather than inferred, and the only place that survives from the
/// nineteen the macro needed.
fn schema_only_default(
    gff_type: &syn::Ident,
    value: Option<&syn::Expr>,
    span: proc_macro2::Span,
) -> Result<TokenStream> {
    let name = gff_type.to_string();
    let variant = match name.as_str() {
        "LocalizedString" => {
            return Ok(quote!(
                ::rakata_formats::gff_schema::DefaultValue::EmptyLocalizedString
            ))
        }
        "String" | "ResRef" => "Text",
        "UInt8" | "UInt16" | "UInt32" | "UInt64" | "Int8" | "Int16" | "Int32" | "Single"
        | "Binary" | "Vector3" | "Vector4" => name.as_str(),
        other => {
            return Err(Error::new(
                span,
                format!(
                    "a `{other}` has no literal default, so it cannot carry a valued absent-value"
                ),
            ))
        }
    };
    let value = value.ok_or_else(|| {
        Error::new(
            span,
            "this absent-value kind carries the engine's own value, so the declaration needs it",
        )
    })?;
    let variant = format_ident!("{variant}");
    Ok(quote!(::rakata_formats::gff_schema::DefaultValue::#variant(#value)))
}

/// The `DefaultValue` a hand-written field's literal builds.
///
/// Its declared GFF type picks the variant, since there is no generated
/// reader whose Rust type could.
fn manual_default_value(
    gff_type: &TokenStream,
    value: Option<&syn::Expr>,
    span: proc_macro2::Span,
) -> Result<TokenStream> {
    let rendered = gff_type.to_string();
    let name = rendered
        .rsplit("::")
        .next()
        .unwrap_or(&rendered)
        .trim()
        .to_owned();
    let ident = format_ident!("{name}");
    schema_only_default(&ident, value, span)
}

/// A label the view records but does not model. It has no reader, so it never
/// carries a substitute.
fn schema_only_entry(entry: &SchemaOnly) -> Result<TokenStream> {
    let label = &entry.label;
    let ty = &entry.gff_type;
    let life = &entry.life;
    let absent = &entry.absent;
    let span = entry.label.span();
    let kind = absent.kind.to_string();
    let why = absent.why.as_ref();
    let cited = || -> Result<TokenStream> {
        let why = why.ok_or_else(|| {
            Error::new(
                span,
                "this absent-value kind cites the finding it came from",
            )
        })?;
        Ok(quote!(::rakata_formats::gff_schema::DocCitation::new(#why)))
    };
    let absent = match kind.as_str() {
        "stamped" | "constructed" => {
            let variant = if kind == "stamped" { format_ident!("Stamped") } else { format_ident!("Constructed") };
            let dv = schema_only_default(ty, absent.value.as_ref(), span)?;
            let why = cited()?;
            quote!(::rakata_formats::gff_schema::AbsentDefault::#variant(#dv, #why))
        }
        "not_a_constant" | "undefined" | "unanswered" => {
            let variant = match kind.as_str() {
                "not_a_constant" => format_ident!("NotAConstant"),
                "undefined" => format_ident!("Undefined"),
                _ => format_ident!("Unanswered"),
            };
            let why = cited()?;
            quote!(::rakata_formats::gff_schema::AbsentDefault::#variant(
                #why, ::rakata_formats::gff_schema::ReaderSubstitute::NotDerived,
            ))
        }
        "unexamined" => quote!(::rakata_formats::gff_schema::AbsentDefault::Unexamined(
            ::rakata_formats::gff_schema::ReaderSubstitute::NotDerived,
        )),
        other => {
            return Err(Error::new(
                span,
                format!("`{other}` is not an absent-value kind; expected stamped, constructed, not_a_constant, undefined, unanswered or unexamined"),
            ))
        }
    };
    Ok(quote! {
        ::rakata_formats::gff_schema::FieldSchema {
            label: #label,
            expected_type: ::rakata_formats::gff_schema::GffType::#ty,
            life: #life,
            required: false,
            absent: #absent,
            children: ::std::option::Option::None,
            constraint: ::std::option::Option::None,
            omit_at_default: ::std::option::Option::None,
        }
    })
}

pub(crate) fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let name = &input.ident;
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(input.span(), "a typed view is a struct"));
    };
    let Fields::Named(named) = &data.fields else {
        return Err(Error::new(
            data.fields.span(),
            "a typed view needs named fields",
        ));
    };

    let members = named
        .named
        .iter()
        .map(Member::parse)
        .collect::<Result<Vec<_>>>()?;
    let schema_only = SchemaOnly::parse_all(&input.attrs)?;

    // A skipped member is placed in the struct literal and in `Default`, and
    // nowhere else: no read, no write, no schema entry.
    let mut idents = Vec::new();
    let mut defaults = Vec::new();
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    let mut entries = Vec::new();
    for member in &members {
        match member {
            Member::Skipped { ident, default } => {
                let seed = match default {
                    Some(value) => quote!(#value),
                    None => quote!(::std::default::Default::default()),
                };
                idents.push(ident);
                defaults.push(seed.clone());
                reads.push(seed);
            }
            Member::Declared(field) => {
                idents.push(&field.ident);
                defaults.push(default_expression(field)?);
                reads.push(read_expression(field)?);
                writes.push(write_statement(field));
                entries.push(schema_entry(field)?);
            }
        }
    }
    let only = schema_only
        .iter()
        .map(schema_only_entry)
        .collect::<Result<Vec<_>>>()?;

    Ok(quote! {
        impl ::std::default::Default for #name {
            /// What the engine holds for a file omitting every label.
            ///
            /// Built from the same absent-values the schema declares, so
            /// correcting one moves this with it. Never `#[derive]`d: that
            /// would be Rust's zeroes, which agree with the audit only by
            /// coincidence and stop agreeing the moment a value is corrected.
            fn default() -> Self {
                Self { #( #idents: #defaults, )* }
            }
        }

        impl #name {
            /// Reads every declared field, substituting the engine's own
            /// absent-value where the file omits one.
            pub fn read_declared_fields(root: &::rakata_formats::GffStruct) -> Self {
                Self { #( #idents: #reads, )* }
            }

            /// Writes every declared field, omitting the ones this view's
            /// schema says it stops emitting at the engine's own default.
            ///
            /// A field whose entry declares no omission is written whatever
            /// it holds, so the fail-safe direction is the default and a
            /// missing opt-in costs a redundant field rather than a value.
            pub fn write_declared_fields(&self, root: &mut ::rakata_formats::GffStruct) {
                #( #writes )*
            }

            /// Every schema entry this view declares.
            ///
            /// A `const` rather than a `static` so a nested field's `children`
            /// can name it: a static cannot be read from a const context, and
            /// a schema entry pointing at a child type has to be.
            pub const DECLARED_SCHEMA: &'static [::rakata_formats::gff_schema::FieldSchema] =
                &[ #( #entries, )* #( #only, )* ];

            /// Every schema entry this view declares.
            pub const fn declared_schema() -> &'static [::rakata_formats::gff_schema::FieldSchema] {
                Self::DECLARED_SCHEMA
            }
        }
    })
}
