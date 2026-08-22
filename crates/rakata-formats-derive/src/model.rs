//! `#[derive(GffModel)]`: one declaration per field, four outputs.
//!
//! Generates `Default`, the reader, the writer and the schema from the same
//! tokens, so requirement 6 of the design holds by construction rather than by
//! a guard comparing copies. The three guards that used to compare them were
//! deleted for exactly this reason.
//!
//! # What this must never do
//!
//! **Name a Rust type.** A field's type decides how to read it, how to write
//! it and which GFF type it maps to, and recording that mapping here makes a
//! closed table somebody maintains. This layer grew one twice: nineteen width
//! tokens in a `macro_rules!`, then sixteen rows in a proc macro, both with
//! rows nothing could reach. Everything goes through
//! `<#ty as GffScalar>`, so the type is copied from the declaration and never
//! matched on. Checkable by grep, and the probe does.
//!
//! **Own a fact.** Every value in the output traces to a token in the
//! declaration or to a trait impl beside a type.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields};

use crate::model_field::{Absent, Declared, ElementId, Life};

pub fn expand(input: &DeriveInput) -> syn::Result<TokenStream> {
    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "GffModel describes a GFF struct, so it derives on a struct",
        ));
    };
    let Fields::Named(named) = &data.fields else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "a GFF struct's fields carry labels, so the Rust fields need names",
        ));
    };

    let declared: Vec<Declared> = named
        .named
        .iter()
        .map(Declared::parse)
        .collect::<syn::Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();

    // A member with no `#[gff]` carries no label and reaches no schema entry,
    // but it is still part of the struct, so both constructors have to fill it.
    let undeclared: Vec<&syn::Ident> = named
        .named
        .iter()
        .filter(|field| !field.attrs.iter().any(|a| a.path().is_ident("gff")))
        .filter_map(|field| field.ident.as_ref())
        .collect();
    let untouched = undeclared
        .iter()
        .map(|ident| quote!(#ident: ::std::default::Default::default()));
    let untouched_read = undeclared
        .iter()
        .map(|ident| quote!(#ident: ::std::default::Default::default()));

    // Labels the view declares without holding them, appended after the
    // declared fields so the writer's indices into the schema do not move.
    let unheld: Vec<Declared> = input
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("gff_entry"))
        .map(Declared::parse_entry)
        .collect::<syn::Result<Vec<_>>>()?;

    let name = &input.ident;
    let entries = declared
        .iter()
        .chain(unheld.iter())
        .map(entry)
        .collect::<syn::Result<Vec<_>>>()?;
    let defaults = declared.iter().map(default_field);
    // A hand-written read still gets its member filled, from the same answer
    // an absent label would take, so the view overwrites rather than having to
    // construct the whole value.
    let reads = declared.iter().map(|field| {
        if field.manual_read {
            let ident = &field.ident;
            let value = fallback(field);
            quote!(#ident: #value)
        } else {
            read_field(field)
        }
    });
    // Indexed against the schema, so a hand-written write does not shift the
    // entry its neighbours are asking about.
    let writes = declared
        .iter()
        .enumerate()
        .filter(|(_, field)| !field.manual_write)
        .map(|(index, field)| write_field(index, field));
    let count = declared.len() + unheld.len();

    // A list's read and write go through these rather than through
    // `read_declared` and `write_declared` directly, so an element type with
    // one hand-written half can still be used by a generated list. The derive
    // supplies each only where every field's matching half is mechanical;
    // otherwise the view writes it, which is where its hatch already lives.
    let element_read = if declared.iter().any(|field| field.manual_read) {
        TokenStream::new()
    } else {
        quote! {
            /// Reads one element of a list of this type.
            pub fn read_element(structure: &::rakata_formats::GffStruct) -> Self {
                Self::read_declared(structure)
            }
        }
    };
    let element_write = if declared.iter().any(|field| field.manual_write) {
        TokenStream::new()
    } else {
        quote! {
            /// Writes one element of a list of this type.
            pub fn write_element(&self, structure: &mut ::rakata_formats::GffStruct) {
                self.write_declared(structure);
            }
        }
    };

    Ok(quote! {
        impl #name {
            /// This view's schema, one entry per declared field.
            pub const SCHEMA: [::rakata_formats::schema::Field; #count] = [ #(#entries),* ];

            /// This type's schema in parts, which is what a container holding
            /// it references.
            ///
            /// One part today for every type; a type flattening a child adds
            /// that child's parts beside its own, so the shared fields stay
            /// one declaration reached twice rather than two copies.
            pub const PARTS: &'static [&'static [::rakata_formats::schema::Field]] =
                &[&Self::SCHEMA];

            /// Reads every declared field off `root`.
            ///
            /// Absent fields take the entry's own answer, so a fallback is
            /// derived from the declaration rather than restated beside it.
            ///
            /// A field declaring a hand-written read is left at that answer
            /// for the view to overwrite.
            pub fn read_declared(root: &::rakata_formats::GffStruct) -> Self {
                Self { #(#reads,)* #(#untouched_read),* }
            }

            /// Writes every declared field onto `root`, leaving out the ones
            /// their entry says the engine's own writer leaves out.
            ///
            /// A field declaring a hand-written write is not touched here.
            pub fn write_declared(&self, root: &mut ::rakata_formats::GffStruct) {
                #(#writes)*
            }

            #element_read
            #element_write
        }

        impl ::std::default::Default for #name {
            /// What a file omitting every label loads to, which is what makes
            /// an authored file land in a known state rather than at zero.
            fn default() -> Self {
                Self { #(#defaults,)* #(#untouched),* }
            }
        }

        impl ::rakata_formats::schema::HasSchema for #name {
            fn schema() -> &'static [::rakata_formats::schema::Field] {
                &Self::SCHEMA
            }
        }
    })
}

/// The schema entry for one field.
fn entry(field: &Declared) -> syn::Result<TokenStream> {
    let label = &field.label;
    let ty = &field.ty;
    let life = life_tokens(&field.life);
    let absent = absent_tokens(field);
    let required = field.required;
    let omission = match &field.omit {
        None => quote!(::std::option::Option::None),
        Some(omission) => {
            let files = &omission.files;
            let when = match omission.test.as_str() {
                "audited_constant" => {
                    // The test is equality with the engine's own absent-value,
                    // so a field the engine has no value for has nothing to
                    // compare against and could never omit.
                    if !matches!(field.absent, Absent::Resolves { .. }) {
                        return Err(syn::Error::new_spanned(
                            files,
                            "audited_constant needs an engine absent-value to compare against",
                        ));
                    }
                    quote!(::rakata_formats::schema::OmitWhen::AuditedConstant)
                }
                "empty" => quote!(::rakata_formats::schema::OmitWhen::Empty),
                "matches" => {
                    let sibling = omission
                        .sibling
                        .as_ref()
                        .expect("the parser pairs matches with a sibling");
                    quote! {
                        ::rakata_formats::schema::OmitWhen::Matches(
                            ::rakata_formats::gff_label!(#sibling),
                        )
                    }
                }
                _ => return Err(syn::Error::new_spanned(files, "unrecognised omission test")),
            };
            quote! {
                ::std::option::Option::Some(::rakata_formats::schema::Omission {
                    when: #when,
                    files: #files,
                })
            }
        }
    };
    let constraint = match &field.range_int {
        None => quote!(::std::option::Option::None),
        Some((low, high)) => quote! {
            ::std::option::Option::Some(
                ::rakata_formats::schema::Constraint::RangeInt(#low, #high),
            )
        },
    };
    // A field the file holds as some other type says so, and the entry takes
    // that type's mapping rather than its own.
    let wire = field.wire.as_ref().unwrap_or(ty);
    let scalar = field.optional.as_ref().unwrap_or(wire);
    if let Some(container) = &field.container {
        let shape = if container == "nested" {
            quote!(::rakata_formats::schema::Shape::Struct { fields: &[] })
        } else {
            quote! {
                ::rakata_formats::schema::Shape::List {
                    element: &[],
                    element_id: ::rakata_formats::schema::ElementId::Positional,
                    split: ::std::option::Option::None,
                }
            }
        };
        let life = life_tokens(&field.life);
        let absent = absent_tokens(field);
        let required = field.required;
        return Ok(quote! {
            ::rakata_formats::schema::Field {
                label: ::rakata_formats::gff_label!(#label),
                shape: #shape,
                life: #life,
                absent: #absent,
                required: #required,
                constraint: ::std::option::Option::None,
                omission: ::std::option::Option::None,
            }
        });
    }
    let shape = match (&field.list, &field.element_id) {
        (None, None) => quote! {
            ::rakata_formats::schema::Shape::Scalar(
                <#scalar as ::rakata_formats::schema::GffScalar>::GFF_TYPE,
            )
        },
        (Some(element), Some(id)) => {
            let id = match id {
                ElementId::Fixed(value) => {
                    quote!(::rakata_formats::schema::ElementId::Fixed(#value))
                }
                ElementId::Positional => quote!(::rakata_formats::schema::ElementId::Positional),
                ElementId::Meaningful => quote!(::rakata_formats::schema::ElementId::Meaningful),
            };
            quote! {
                ::rakata_formats::schema::Shape::List {
                    element: <#element>::PARTS,
                    element_id: #id,
                    split: ::std::option::Option::None,
                }
            }
        }
        // Both or neither: an element type with no id would leave the writer
        // guessing, and an id with no element type names nothing.
        _ => {
            return Err(syn::Error::new_spanned(
                label,
                "a list declares both its element type and its element id",
            ))
        }
    };
    Ok(quote! {
        ::rakata_formats::schema::Field {
            label: ::rakata_formats::gff_label!(#label),
            shape: #shape,
            life: #life,
            absent: #absent,
            required: #required,
            constraint: #constraint,
            omission: #omission,
        }
    })
}

fn life_tokens(life: &Life) -> TokenStream {
    match life {
        Life::Live => quote!(::rakata_formats::schema::Life::Live),
        Life::Unexamined => quote!(::rakata_formats::schema::Life::Unexamined),
        Life::ReadOnlyDead(why) => {
            quote!(::rakata_formats::schema::Life::ReadOnlyDead(#why))
        }
        Life::WriteOnlyDead(why) => {
            quote!(::rakata_formats::schema::Life::WriteOnlyDead(#why))
        }
    }
}

/// The absent-value entry, and the one place the field's own type is used to
/// turn a literal into a value without this crate naming the type.
fn absent_tokens(field: &Declared) -> TokenStream {
    // The recorded value takes the wire type where one is declared, so a
    // field the file holds wide does not record its absent-value narrow.
    // An optional field's value is at the type inside the `Option`: the
    // engine resolves a label to a value, never to an absence.
    let held = field.optional.as_ref().unwrap_or(&field.ty);
    let ty = field.wire.as_ref().unwrap_or(held);
    let own = held;
    let hatched = field.manual_read && field.manual_write;
    // A container carries no absent value and no chosen substitute: none of
    // the audit's list or struct entries declares either. What it does hand
    // back is an empty one, and saying so is what keeps a consumer from
    // meeting a finding with nothing beside it.
    // An optional field's model holds the absence, so it has no substitute.
    // The engine's finding is untouched: where the engine resolves a missing
    // label to a value, that is still what it does, and `Resolves` has no
    // substitute slot to contradict.
    if let (Some(_), Absent::Silent { why, .. }) = (&field.optional, &field.absent) {
        let why = silence_tokens(why);
        return quote! {
            ::rakata_formats::schema::Absent::Silent(
                #why,
                ::rakata_formats::schema::Substitute::NoValue,
            )
        };
    }
    if field.list.is_some() || field.container.is_some() {
        let why = match &field.absent {
            Absent::Resolves { .. } => quote!(::rakata_formats::schema::Silence::NotAConstant),
            Absent::Silent { why, .. } => silence_tokens(why),
        };
        return quote! {
            ::rakata_formats::schema::Absent::Silent(
                #why,
                ::rakata_formats::schema::Substitute::TypeDefault(
                    ::rakata_formats::schema::Produced::new(|| {
                        ::rakata_formats::GffValue::List(::std::vec::Vec::new())
                    }),
                ),
            )
        };
    }
    match &field.absent {
        Absent::Resolves { how, value } => {
            let how = match how.as_str() {
                "constructed" => quote!(::rakata_formats::schema::Resolution::Constructed),
                _ => quote!(::rakata_formats::schema::Resolution::Stamped),
            };
            let produced = produced_value(ty, own, value.as_ref(), hatched);
            // An optional field keeps the absence rather than taking the
            // engine's value, which is the only other thing a reader may do.
            let taken = if field.optional.is_some() {
                quote!(::rakata_formats::schema::Taken::PresenceKept)
            } else {
                quote!(::rakata_formats::schema::Taken::Same)
            };
            quote! {
                ::rakata_formats::schema::Absent::Resolves(#how, #produced, #taken)
            }
        }
        Absent::Silent { why, substitute } => {
            let why = silence_tokens(why);
            let produced = produced_value(ty, own, substitute.as_ref(), hatched);
            let substitute = match (field.from_siblings, substitute) {
                (true, _) => quote!(::rakata_formats::schema::Substitute::FromSiblings),
                (false, None) => {
                    quote!(::rakata_formats::schema::Substitute::TypeDefault(#produced))
                }
                (false, Some(_)) => quote!(::rakata_formats::schema::Substitute::Ours(#produced)),
            };
            quote! { ::rakata_formats::schema::Absent::Silent(#why, #substitute) }
        }
    }
}

/// A produced value, at the wire type, from a declared expression or from the
/// field type's own default.
///
/// A value spelled out means somebody established a specific number. Three
/// quarters of them are the type's default, and writing that out put the
/// ordinary case in the same shape as the real one.
fn produced_value(
    wire: &syn::Type,
    own: &syn::Type,
    value: Option<&syn::Expr>,
    hatched: bool,
) -> TokenStream {
    // A declared value is written at the field's own type, the same as the
    // member it stands for, so both forms cross to the wire type the same way.
    // `From<T> for T` makes that a no-op where no wire type is declared.
    // A hatched field's declared value is at the wire type, so its unwritten
    // form is that type's default rather than the member's.
    let from = if hatched { wire } else { own };
    let inner = match value {
        Some(value) => quote!(#value),
        None => quote!(<#from as ::std::default::Default>::default()),
    };
    // A field with both halves hand-written has nothing generated reading its
    // declared value, so that value describes the file and is already at the
    // wire type. Everywhere else it stands for the member and crosses.
    let inner = if hatched {
        inner
    } else {
        quote!(<#wire as ::std::convert::From<#own>>::from(#inner))
    };
    quote! {
        ::rakata_formats::schema::Produced::new(|| {
            <#wire as ::rakata_formats::schema::GffScalar>::to_gff_value(#inner)
        })
    }
}

fn silence_tokens(why: &str) -> TokenStream {
    match why {
        "not_a_constant" => quote!(::rakata_formats::schema::Silence::NotAConstant),
        "undefined" => quote!(::rakata_formats::schema::Silence::Undefined),
        "unanswered" => quote!(::rakata_formats::schema::Silence::Unanswered),
        _ => quote!(::rakata_formats::schema::Silence::Unexamined),
    }
}

/// `Default` takes the same answer the reader gives an absent field, so the
/// two cannot drift: a `Default` value and an omitted-label read are the same
/// question asked twice.
fn default_field(field: &Declared) -> TokenStream {
    let ident = &field.ident;
    let value = fallback(field);
    quote!(#ident: #value)
}

/// What an absent label resolves to, in the field's own type.
fn fallback(field: &Declared) -> TokenStream {
    let ty = &field.ty;
    if field.list.is_some() || field.optional.is_some() {
        return quote!(<#ty as ::std::default::Default>::default());
    }
    match &field.absent {
        Absent::Resolves {
            value: Some(value), ..
        }
        | Absent::Silent {
            substitute: Some(value),
            ..
        } => quote!(#value),
        _ => quote!(<#ty as ::std::default::Default>::default()),
    }
}

fn read_field(field: &Declared) -> TokenStream {
    let ident = &field.ident;
    let label = &field.label;
    let ty = &field.ty;
    let fallback = fallback(field);
    if let Some(inner) = &field.optional {
        return quote! {
            #ident: root
                .field(#label)
                .and_then(<#inner as ::rakata_formats::schema::GffScalar>::from_gff_value)
        };
    }
    if let Some(element) = &field.list {
        // A label of the wrong type reads as absent, the same as every other
        // field: a mistyped list is not a read failure.
        return quote! {
            #ident: match root.field(#label) {
                ::std::option::Option::Some(::rakata_formats::GffValue::List(items)) => {
                    items.iter().map(<#element>::read_element).collect()
                }
                _ => #fallback,
            }
        };
    }
    quote! {
        #ident: root
            .field(#label)
            .and_then(<#ty as ::rakata_formats::schema::GffScalar>::from_gff_value)
            .unwrap_or_else(|| #fallback)
    }
}

/// One field's write, and the omission decision routed through its entry.
///
/// The entry answers rather than this restating its test, so correcting an
/// omission moves the writer with it.
fn write_field(index: usize, field: &Declared) -> TokenStream {
    let ident = &field.ident;
    let label = &field.label;
    let ty = &field.ty;
    // The read needs no equivalent: a type tolerating the wider encoding is
    // what `GffScalar` already states, so only the emitted one is a choice.
    if let Some(inner) = &field.optional {
        // Nothing is written for a value the model says was not there, which
        // is the half that makes the round trip hold.
        return quote! {
            if let ::std::option::Option::Some(held) = &self.#ident {
                ::rakata_formats::gff::upsert_field(
                    root,
                    ::rakata_formats::gff_label!(#label),
                    <#inner as ::rakata_formats::schema::GffScalar>::to_gff_value(
                        ::std::clone::Clone::clone(held),
                    ),
                );
            }
        };
    }
    if let Some(element) = &field.list {
        let id = match field.element_id {
            Some(ElementId::Positional) | None => quote! {
                ::std::convert::TryFrom::try_from(index).unwrap_or(0)
            },
            Some(ElementId::Fixed(ref value)) => quote!(#value),
            // The id is data the view holds, so its write is hand-written and
            // this arm is never generated.
            Some(ElementId::Meaningful) => quote!(0),
        };
        return quote! {
            {
                let items: ::std::vec::Vec<::rakata_formats::GffStruct> = self
                    .#ident
                    .iter()
                    .enumerate()
                    .map(|(index, element)| {
                        let _ = index;
                        let mut inner = ::rakata_formats::GffStruct::new(#id);
                        <#element>::write_element(element, &mut inner);
                        inner
                    })
                    .collect();
                let value = ::rakata_formats::GffValue::List(items);
                if !Self::SCHEMA[#index].may_omit(&value) {
                    ::rakata_formats::gff::upsert_field(
                        root,
                        ::rakata_formats::gff_label!(#label),
                        value,
                    );
                }
            }
        };
    }
    let value = match &field.wire {
        None => quote! {
            <#ty as ::rakata_formats::schema::GffScalar>::to_gff_value(
                ::std::clone::Clone::clone(&self.#ident),
            )
        },
        Some(wire) => quote! {
            <#wire as ::rakata_formats::schema::GffScalar>::to_gff_value(
                <#wire as ::std::convert::From<#ty>>::from(
                    ::std::clone::Clone::clone(&self.#ident),
                ),
            )
        },
    };
    quote! {
        {
            let value = #value;
            if !Self::SCHEMA[#index].may_omit(&value) {
                ::rakata_formats::gff::upsert_field(
                    root,
                    ::rakata_formats::gff_label!(#label),
                    value,
                );
            }
        }
    }
}
