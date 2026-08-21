//! Parsing one field's declaration into the seven facts.

use proc_macro2::TokenStream;
use quote::{quote, ToTokens};
use syn::spanned::Spanned;
use syn::{Attribute, Error, Expr, Field, Ident, LitInt, LitStr, Result, Type};

/// A scalar width, as read off the declared Rust type.
///
/// The table is closed because GFF's is. Anything not here is either a
/// container or a mistake, and both want an error at the field.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scalar {
    /// The Rust type as written.
    pub(crate) rust: &'static str,
    /// The `gff::get_*` helper that reads it.
    pub(crate) getter: &'static str,
    /// The `GffValue` variant a writer emits.
    pub(crate) value: &'static str,
    /// The `GffType` the schema records.
    pub(crate) gff_type: &'static str,
    /// The `DefaultValue` variant an absent-value literal builds.
    pub(crate) default_value: &'static str,
}

const SCALARS: &[Scalar] = &[
    Scalar {
        rust: "String",
        getter: "get_string",
        value: "String",
        gff_type: "String",
        default_value: "Text",
    },
    Scalar {
        rust: "ResRef",
        getter: "get_resref",
        value: "ResRef",
        gff_type: "ResRef",
        default_value: "Text",
    },
    Scalar {
        rust: "u8",
        getter: "get_u8",
        value: "UInt8",
        gff_type: "UInt8",
        default_value: "UInt8",
    },
    Scalar {
        rust: "u16",
        getter: "get_u16",
        value: "UInt16",
        gff_type: "UInt16",
        default_value: "UInt16",
    },
    Scalar {
        rust: "u32",
        getter: "get_u32",
        value: "UInt32",
        gff_type: "UInt32",
        default_value: "UInt32",
    },
    Scalar {
        rust: "u64",
        getter: "get_u64",
        value: "UInt64",
        gff_type: "UInt64",
        default_value: "UInt64",
    },
    Scalar {
        rust: "i8",
        getter: "get_i8",
        value: "Int8",
        gff_type: "Int8",
        default_value: "Int8",
    },
    Scalar {
        rust: "i16",
        getter: "get_i16",
        value: "Int16",
        gff_type: "Int16",
        default_value: "Int16",
    },
    Scalar {
        rust: "i32",
        getter: "get_i32",
        value: "Int32",
        gff_type: "Int32",
        default_value: "Int32",
    },
    Scalar {
        rust: "f32",
        getter: "get_f32",
        value: "Single",
        gff_type: "Single",
        default_value: "Single",
    },
    Scalar {
        rust: "bool",
        getter: "get_bool",
        value: "UInt8",
        gff_type: "UInt8",
        default_value: "UInt8",
    },
    Scalar {
        rust: "GffLocalizedString",
        getter: "get_locstring",
        value: "LocalizedString",
        gff_type: "LocalizedString",
        default_value: "EmptyLocalizedString",
    },
    Scalar {
        rust: "Vec<u8>",
        getter: "get_binary",
        value: "Binary",
        gff_type: "Binary",
        default_value: "Binary",
    },
    // The two array widths are keyed with the spaces already stripped,
    // because that is what `type_name` renders and a key with a space in it
    // can never match. Nothing in the fourteen views used one, so the table
    // carried an unreachable row until the probe carried a type to it.
    Scalar {
        rust: "[f32;3]",
        getter: "",
        value: "Vector3",
        gff_type: "Vector3",
        default_value: "Vector3",
    },
    Scalar {
        rust: "[f32;4]",
        getter: "",
        value: "Vector4",
        gff_type: "Vector4",
        default_value: "Vector4",
    },
];

/// A flag the file holds as a `WORD` rather than a `BYTE`. One field in the
/// fourteen is like this, `Fac`'s `FactionGlobal`, and it is the only case
/// where the declared Rust type does not settle the encoding on its own.
const BOOL16: Scalar = Scalar {
    rust: "bool",
    getter: "get_bool",
    value: "UInt16",
    gff_type: "UInt16",
    default_value: "UInt16",
};

pub(crate) fn scalar_named(name: &str) -> Option<&'static Scalar> {
    SCALARS.iter().find(|s| s.rust == name)
}

/// Fact two: what sits under the label.
///
/// A variant rather than a pair of struct fields, so a list's element id has
/// somewhere to live and the next structural discovery has somewhere to go.
pub(crate) enum Shape {
    /// One value, at one of the widths above.
    Scalar(&'static Scalar),
    /// A value the model records the presence of. `None` is not a default,
    /// it is the absence itself, so nothing is substituted and nothing is
    /// written back.
    OptionalScalar(&'static Scalar),
    /// A struct under this label, modelled as `Option<T>`.
    Nested {
        element: Type,
        element_id: TokenStream,
    },
    /// A list of structs, modelled as `Vec<T>`.
    List {
        element: Type,
        element_id: TokenStream,
    },
    /// The codec is hand-written. The schema entry is still declared here, so
    /// nothing about the field is written down twice, and a hand-written list
    /// still names the element schema its entries are checked against.
    Manual {
        gff_type: TokenStream,
        element: Option<Type>,
    },
}

/// Fact four, split as `AbsentDefault` splits it: what the engine holds, and
/// whether that is a value anyone established.
pub(crate) struct Absent {
    /// `stamped`, `constructed`, `not_a_constant`, `undefined`,
    /// `unanswered` or `unexamined`.
    pub(crate) kind: Ident,
    /// The literal, where the finding carries one. Absent for a localized
    /// string, whose only engine default is the empty one, so writing it
    /// would carry no information.
    pub(crate) value: Option<Expr>,
    /// The finding, quoted. `unexamined` is the one kind with nothing to
    /// cite, and its arm rejects a citation.
    pub(crate) why: Option<LitStr>,
}

/// A struct member the derive has to place, whether or not it is a field.
pub(crate) enum Member {
    /// Carries the seven facts, so it reads, writes and has a schema entry.
    Declared(Box<Declared>),
    /// Not a GFF field at all.
    ///
    /// One label decomposed across several model members is why this exists:
    /// `utm`'s `BuySellFlag` is read once and split three ways, and only one
    /// of the three can carry the label. The rest have nothing to declare, so
    /// they say so rather than inventing a label to satisfy the grammar.
    Skipped { ident: Ident, default: Option<Expr> },
}

impl Member {
    /// Reads one struct member, declared or skipped.
    pub(crate) fn parse(field: &Field) -> Result<Self> {
        let ident = field
            .ident
            .clone()
            .ok_or_else(|| Error::new(field.span(), "a view needs named fields"))?;
        if skipped(&field.attrs)? {
            let raw = parse_attributes(&field.attrs, field.span())?;
            if raw.label.is_some() {
                return Err(Error::new(
                    field.span(),
                    "a skipped member is not a GFF field, so it carries no label",
                ));
            }
            return Ok(Member::Skipped {
                ident,
                default: raw.default,
            });
        }
        Ok(Member::Declared(Box::new(Declared::parse(field)?)))
    }
}

/// Whether a member opts out of being a field at all.
fn skipped(attrs: &[Attribute]) -> Result<bool> {
    let mut found = false;
    for attr in attrs.iter().filter(|a| a.path().is_ident("gff")) {
        let list = attr.meta.require_list()?;
        for tree in list.tokens.clone() {
            if let proc_macro2::TokenTree::Ident(ident) = tree {
                if ident == "skip" {
                    found = true;
                }
            }
        }
    }
    Ok(found)
}

/// One field, as the seven facts.
pub(crate) struct Declared {
    pub(crate) ident: Ident,
    pub(crate) label: LitStr,
    pub(crate) shape: Shape,
    pub(crate) life: TokenStream,
    pub(crate) absent: Absent,
    pub(crate) required: bool,
    pub(crate) constraint: TokenStream,
    pub(crate) omit: TokenStream,
    /// What `Default` and the generated reader seed a hand-written field
    /// with, since neither can derive it from a label nobody reads here.
    pub(crate) manual_default: Option<Expr>,
}

/// Renders a type the way it was written, so the scalar table can match on it.
fn type_name(ty: &Type) -> String {
    ty.to_token_stream().to_string().replace(' ', "")
}

/// Pulls `T` out of `Wrapper<T>`.
fn generic_argument(ty: &Type, wrapper: &str) -> Option<Type> {
    let Type::Path(path) = ty else { return None };
    let last = path.path.segments.last()?;
    if last.ident != wrapper {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    match args.args.first()? {
        syn::GenericArgument::Type(inner) => Some(inner.clone()),
        _ => None,
    }
}

/// What the derive parses out of one `#[gff(...)]` before the facts are built.
#[derive(Default)]
struct Raw {
    label: Option<LitStr>,
    life: Option<TokenStream>,
    absent: Option<Absent>,
    required: bool,
    constraint: Option<TokenStream>,
    omit: Option<TokenStream>,
    element: Option<Type>,
    element_id: Option<LitInt>,
    encoding: Option<Ident>,
    manual: bool,
    manual_type: Option<Ident>,
    default: Option<Expr>,
}

/// Parses `life = <kind>` or `life = <kind>("why")`.
fn parse_life(meta: &syn::meta::ParseNestedMeta<'_>) -> Result<TokenStream> {
    let value = meta.value()?;
    let call: Expr = value.parse()?;
    match &call {
        Expr::Path(path) if path.path.is_ident("unexamined") => {
            Ok(quote!(::rakata_formats::gff_schema::FieldLife::Unexamined))
        }
        Expr::Call(call) => {
            let Expr::Path(name) = &*call.func else {
                return Err(Error::new(call.span(), "expected a liveness kind"));
            };
            let why = call.args.first().ok_or_else(|| {
                Error::new(call.span(), "this liveness kind needs its finding quoted")
            })?;
            let ident = name.path.require_ident()?;
            match ident.to_string().as_str() {
                "live" => Ok(quote!(::rakata_formats::gff_schema::FieldLife::Live(
                    ::rakata_formats::gff_schema::DocCitation::new(#why)
                ))),
                "read_only_dead" => {
                    Ok(quote!(::rakata_formats::gff_schema::FieldLife::ReadOnlyDead(#why)))
                }
                "write_only_dead" => {
                    Ok(quote!(::rakata_formats::gff_schema::FieldLife::WriteOnlyDead(#why)))
                }
                other => Err(Error::new(
                    ident.span(),
                    format!("`{other}` is not a liveness kind; expected live, read_only_dead, write_only_dead or unexamined"),
                )),
            }
        }
        other => Err(Error::new(
            other.span(),
            "expected `unexamined` or a kind with its finding, such as `live(\"...\")`",
        )),
    }
}

/// Parses `absent = <kind>(<value>?, why = "...")`.
fn parse_absent(meta: &syn::meta::ParseNestedMeta<'_>) -> Result<Absent> {
    let call: Expr = meta.value()?.parse()?;
    let Expr::Call(call) = call else {
        return Err(Error::new(
            call.span(),
            "expected an absent-value kind, such as `stamped(0, why = \"...\")`",
        ));
    };
    let Expr::Path(name) = &*call.func else {
        return Err(Error::new(
            call.func.span(),
            "expected an absent-value kind",
        ));
    };
    let kind = name.path.require_ident()?.clone();

    let mut value = None;
    let mut why = None;
    for arg in &call.args {
        match arg {
            Expr::Assign(assign) => {
                let Expr::Path(key) = &*assign.left else {
                    return Err(Error::new(assign.left.span(), "expected `why`"));
                };
                if !key.path.is_ident("why") {
                    return Err(Error::new(
                        assign.left.span(),
                        "the only named argument here is `why`",
                    ));
                }
                let Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(text),
                    ..
                }) = &*assign.right
                else {
                    return Err(Error::new(assign.right.span(), "a finding is quoted"));
                };
                why = Some(text.clone());
            }
            other => value = Some(other.clone()),
        }
    }
    Ok(Absent { kind, value, why })
}

/// Parses `omit = audited_constant(n)`, `empty(n)` or `matches("Label", n)`.
fn parse_omit(meta: &syn::meta::ParseNestedMeta<'_>) -> Result<TokenStream> {
    let call: Expr = meta.value()?.parse()?;
    let Expr::Call(call) = call else {
        return Err(Error::new(
            call.span(),
            "expected an omission condition with its file count",
        ));
    };
    let Expr::Path(name) = &*call.func else {
        return Err(Error::new(
            call.func.span(),
            "expected an omission condition",
        ));
    };
    let ident = name.path.require_ident()?;
    let args: Vec<&Expr> = call.args.iter().collect();
    let when = match (ident.to_string().as_str(), args.as_slice()) {
        ("audited_constant", [_]) => quote!(::rakata_formats::gff_schema::OmitWhen::AuditedConstant),
        ("empty", [_]) => quote!(::rakata_formats::gff_schema::OmitWhen::Empty),
        ("matches", [sibling, _]) => {
            quote!(::rakata_formats::gff_schema::OmitWhen::Matches(#sibling))
        }
        (other, _) => {
            return Err(Error::new(
                ident.span(),
                format!("`{other}` is not an omission condition; expected audited_constant, empty or matches"),
            ))
        }
    };
    let files = args.last().ok_or_else(|| {
        Error::new(
            call.span(),
            "an omission records how many files were looked at",
        )
    })?;
    Ok(quote!(::std::option::Option::Some(
        ::rakata_formats::gff_schema::OmitAtDefault { when: #when, files: #files }
    )))
}

/// Parses `constraint = int(min, max)` or `float(min, max)`.
fn parse_constraint(meta: &syn::meta::ParseNestedMeta<'_>) -> Result<TokenStream> {
    let call: Expr = meta.value()?.parse()?;
    let Expr::Call(call) = call else {
        return Err(Error::new(
            call.span(),
            "expected `int(min, max)` or `float(min, max)`",
        ));
    };
    let Expr::Path(name) = &*call.func else {
        return Err(Error::new(call.func.span(), "expected `int` or `float`"));
    };
    let ident = name.path.require_ident()?;
    let args: Vec<&Expr> = call.args.iter().collect();
    let [min, max] = args.as_slice() else {
        return Err(Error::new(
            call.span(),
            "a range constraint takes a minimum and a maximum",
        ));
    };
    let variant = match ident.to_string().as_str() {
        "int" => quote!(RangeInt),
        "float" => quote!(RangeFloat),
        other => {
            return Err(Error::new(
                ident.span(),
                format!("`{other}` is not a constraint kind; expected int or float"),
            ))
        }
    };
    Ok(quote!(::std::option::Option::Some(
        ::rakata_formats::gff_schema::FieldConstraint::#variant(#min, #max)
    )))
}

/// Splits the one positional argument, the label, off the front.
///
/// `syn::meta` has no notion of a positional argument, so the label is taken
/// from the raw tokens before the rest is handed to it. Every field has a
/// label and it is never in doubt, which is what earns it the position.
fn split_label(tokens: TokenStream) -> (Option<LitStr>, TokenStream) {
    let mut trees = tokens.into_iter().peekable();
    let Some(proc_macro2::TokenTree::Literal(literal)) = trees.peek().cloned() else {
        return (None, trees.collect());
    };
    let Ok(label) = syn::parse_str::<LitStr>(&literal.to_string()) else {
        return (None, trees.collect());
    };
    trees.next();
    if let Some(proc_macro2::TokenTree::Punct(punct)) = trees.peek() {
        if punct.as_char() == ',' {
            trees.next();
        }
    }
    (Some(label), trees.collect())
}

fn parse_attributes(attrs: &[Attribute], span: proc_macro2::Span) -> Result<Raw> {
    let mut raw = Raw::default();
    let mut seen = false;
    for attr in attrs.iter().filter(|a| a.path().is_ident("gff")) {
        seen = true;
        let list = attr.meta.require_list()?;
        let (label, rest) = split_label(list.tokens.clone());
        if label.is_some() {
            raw.label = label;
        }
        let parser = syn::meta::parser(|meta| {
            if meta.path.is_ident("life") {
                raw.life = Some(parse_life(&meta)?);
            } else if meta.path.is_ident("absent") {
                raw.absent = Some(parse_absent(&meta)?);
            } else if meta.path.is_ident("required") {
                raw.required = true;
            } else if meta.path.is_ident("constraint") {
                raw.constraint = Some(parse_constraint(&meta)?);
            } else if meta.path.is_ident("omit") {
                raw.omit = Some(parse_omit(&meta)?);
            } else if meta.path.is_ident("element") {
                raw.element = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("element_id") {
                raw.element_id = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("encoding") {
                raw.encoding = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("default") {
                raw.default = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("skip") {
                // Handled before the facts are read; see `Member::parse`.
            } else if meta.path.is_ident("manual") {
                raw.manual = true;
                let inner;
                syn::parenthesized!(inner in meta.input);
                raw.manual_type = Some(inner.parse()?);
            } else {
                return Err(meta.error(
                    "unrecognized fact; a field carries a label, life, absent, required, constraint, omit, element, element_id, encoding, default and manual",
                ));
            }
            Ok(())
        });
        syn::parse::Parser::parse2(parser, rest)?;
    }
    if !seen {
        return Err(Error::new(
            span,
            "every field needs a `#[gff(...)]` declaration",
        ));
    }
    Ok(raw)
}

impl Declared {
    /// Builds the seven facts for one field, erroring at the field's own span.
    pub(crate) fn parse(field: &Field) -> Result<Self> {
        let ident = field
            .ident
            .clone()
            .ok_or_else(|| Error::new(field.span(), "a view needs named fields"))?;
        let mut raw = parse_attributes(&field.attrs, field.span())?;
        let shape = Self::shape(field, &raw)?;
        let label = raw.label.take().ok_or_else(|| {
            Error::new(field.span(), "a field's declaration starts with its label")
        })?;
        let life = raw.life.take().ok_or_else(|| {
            Error::new(
                field.span(),
                "say what the engine does with this field, or `life = unexamined`",
            )
        })?;
        let absent = raw.absent.take().ok_or_else(|| {
            Error::new(
                field.span(),
                "say what the engine holds when this label is absent",
            )
        })?;
        Ok(Self {
            ident,
            label,
            shape,
            life,
            absent,
            required: raw.required,
            constraint: raw
                .constraint
                .unwrap_or_else(|| quote!(::std::option::Option::None)),
            omit: raw
                .omit
                .unwrap_or_else(|| quote!(::std::option::Option::None)),
            manual_default: raw.default,
        })
    }

    /// Fact two, read off the declared type unless the field overrides it.
    fn shape(field: &Field, raw: &Raw) -> Result<Shape> {
        let ty = &field.ty;
        if raw.manual {
            let named = raw.manual_type.clone().ok_or_else(|| {
                Error::new(
                    field.span(),
                    "a hand-written field still declares its GFF type, as `manual(List)`",
                )
            })?;
            return Ok(Shape::Manual {
                gff_type: quote!(::rakata_formats::gff_schema::GffType::#named),
                element: raw.element.clone(),
            });
        }

        let element_id = raw
            .element_id
            .as_ref()
            .map_or_else(|| quote!(0), ToTokens::to_token_stream);

        if let Some(inner) = generic_argument(ty, "Vec") {
            if type_name(ty) != "Vec<u8>" {
                let element = raw.element.clone().unwrap_or(inner);
                return Ok(Shape::List {
                    element,
                    element_id,
                });
            }
        }
        if let Some(inner) = generic_argument(ty, "Option") {
            let name = type_name(&inner);
            return match scalar_named(&name) {
                Some(scalar) => Ok(Shape::OptionalScalar(Self::encoded(scalar, raw))),
                None => {
                    let element = raw.element.clone().unwrap_or(inner);
                    Ok(Shape::Nested {
                        element,
                        element_id,
                    })
                }
            };
        }
        let name = type_name(ty);
        scalar_named(&name)
            .map(|scalar| Shape::Scalar(Self::encoded(scalar, raw)))
            .ok_or_else(|| {
                Error::new(
                    ty.span(),
                    format!("`{name}` is not a GFF scalar; a struct is `Option<T>`, a list is `Vec<T>`, and a hand-written codec is `manual(..)`"),
                )
            })
    }

    /// The one place a declared type is not the whole answer: a flag the file
    /// holds as a `WORD` rather than a `BYTE`.
    fn encoded(scalar: &'static Scalar, raw: &Raw) -> &'static Scalar {
        match &raw.encoding {
            Some(name) if scalar.rust == "bool" && name == "u16" => &BOOL16,
            _ => scalar,
        }
    }
}

/// A label the view records but does not model.
///
/// It has no Rust field, so it hangs off the struct rather than off a member,
/// and it is the one place a GFF type is named rather than read: there is no
/// declared type to read it from.
pub(crate) struct SchemaOnly {
    pub(crate) label: LitStr,
    pub(crate) gff_type: Ident,
    pub(crate) life: TokenStream,
    pub(crate) absent: Absent,
}

impl SchemaOnly {
    /// Collects every `schema_only(...)` on the struct, in declaration order.
    pub(crate) fn parse_all(attrs: &[Attribute]) -> Result<Vec<Self>> {
        let mut entries = Vec::new();
        for attr in attrs.iter().filter(|a| a.path().is_ident("gff")) {
            attr.parse_nested_meta(|meta| {
                if !meta.path.is_ident("schema_only") {
                    return Err(
                        meta.error("the only fact a view carries as a whole is `schema_only`")
                    );
                }
                let inner;
                syn::parenthesized!(inner in meta.input);
                let tokens: TokenStream = inner.parse()?;
                let (label, rest) = split_label(tokens);
                let label = label.ok_or_else(|| {
                    Error::new(
                        meta.path.span(),
                        "a schema-only entry starts with its label",
                    )
                })?;

                let mut gff_type = None;
                let mut life = None;
                let mut absent = None;
                let parser = syn::meta::parser(|meta| {
                    if meta.path.is_ident("shape") {
                        gff_type = Some(meta.value()?.parse::<Ident>()?);
                    } else if meta.path.is_ident("life") {
                        life = Some(parse_life(&meta)?);
                    } else if meta.path.is_ident("absent") {
                        absent = Some(parse_absent(&meta)?);
                    } else {
                        return Err(meta
                            .error("a schema-only entry carries a label, shape, life and absent"));
                    }
                    Ok(())
                });
                syn::parse::Parser::parse2(parser, rest)?;

                let span = label.span();
                entries.push(SchemaOnly {
                    label,
                    gff_type: gff_type.ok_or_else(|| {
                        Error::new(
                            span,
                            "a schema-only entry names its GFF type, as `shape = UInt8`",
                        )
                    })?,
                    life: life.ok_or_else(|| {
                        Error::new(span, "say what the engine does with this label")
                    })?,
                    absent: absent.ok_or_else(|| {
                        Error::new(span, "say what the engine holds when this label is absent")
                    })?,
                });
                Ok(())
            })?;
        }
        Ok(entries)
    }
}
