//! Parsing one declared field into the facts it carries.
//!
//! One attribute key per fact, positionless and optional. A field with nothing
//! established says so by leaving keys off rather than by writing a placeholder
//! into each.

use syn::spanned::Spanned;
use syn::{Expr, Field, Ident, LitInt, LitStr, Type};

/// An omission: which test decides it, and the population it was measured
/// across.
pub struct Omission {
    pub test: String,
    pub sibling: Option<LitStr>,
    pub files: LitInt,
}

/// The last path segment of a type, as a string.
fn quote_ident(ty: &Type) -> String {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// The struct id an element carries.
pub enum ElementId {
    Fixed(LitInt),
    Positional,
    Meaningful,
}

/// What the engine does with a label.
pub enum Life {
    Live,
    ReadOnlyDead(String),
    WriteOnlyDead(String),
    Unexamined,
}

/// What happens when the label is missing.
pub enum Absent {
    /// The engine resolves it to a value and our reader takes the same one.
    /// `None` where the value is the field type's own default, which is
    /// three quarters of them.
    Resolves { how: String, value: Option<Expr> },
    /// The engine names no value; the substitute is ours or the type's.
    Silent {
        why: String,
        substitute: Option<Expr>,
    },
}

/// One field, parsed.
pub struct Declared {
    pub ident: Ident,
    pub ty: Type,
    pub label: LitStr,
    pub life: Life,
    pub absent: Absent,
    pub required: bool,
    /// The omission test and the population it was measured across.
    pub omit: Option<Omission>,
    /// Inclusive integer bounds the engine clamps a read value into.
    pub range_int: Option<(Expr, Expr)>,
    /// The type the file holds this field as, where it is not the field's own.
    pub wire: Option<Type>,
    /// The element type, for a list.
    pub list: Option<Type>,
    /// The inner type, for a field that holds the label's absence itself.
    pub optional: Option<Type>,
    /// A container the view declares without modelling what it holds.
    pub container: Option<String>,
    /// The struct id the engine's writer puts on each element.
    pub element_id: Option<ElementId>,
    /// Our reader works the value out from sibling fields.
    pub from_siblings: bool,
    /// The read is hand-written on the view, so generate everything but it.
    pub manual_read: bool,
    /// The write is hand-written on the view, so generate everything but it.
    pub manual_write: bool,
}

impl Declared {
    /// A label the view declares without holding it in a member.
    ///
    /// Some labels are established facts with nowhere to live: a second
    /// spelling of a field that already has one, or a value the engine
    /// resolves that no consumer has asked for. Leaving them out of the schema
    /// would make an unrecognised-field check fire on files that are correct.
    ///
    /// `wire` is required rather than optional here, because there is no
    /// field type to take the mapping from.
    pub fn parse_entry(attr: &syn::Attribute) -> syn::Result<Self> {
        let parsed = attr.parse_args_with(Parsed::parse)?;
        // A container needs no wire type: it holds a shape rather than a
        // value, and the view models neither.
        let ty = match (&parsed.wire, &parsed.container) {
            (Some(ty), _) => ty.clone(),
            (None, Some(_)) => syn::parse_quote!(u8),
            (None, None) => {
                return Err(syn::Error::new_spanned(
                    attr,
                    "an entry with no member names the type the file holds it as, \
                     with wire, or names the container it is with container",
                ))
            }
        };
        Ok(Self {
            ident: Ident::new("_entry", attr.span()),
            ty,
            label: parsed.label,
            life: parsed.life,
            absent: parsed.absent.unwrap_or(Absent::Silent {
                why: "unexamined".to_owned(),
                substitute: None,
            }),
            required: parsed.required,
            omit: parsed.omit,
            range_int: parsed.range_int,
            wire: parsed.wire,
            list: parsed.list,
            optional: parsed.optional,
            container: parsed.container,
            element_id: parsed.element_id,
            from_siblings: parsed.from_siblings,
            manual_read: true,
            manual_write: true,
        })
    }

    /// Returns `None` for a field carrying no `#[gff(...)]`, which is how a
    /// view keeps a member the format has no label for.
    pub fn parse(field: &Field) -> syn::Result<Option<Self>> {
        let Some(attr) = field.attrs.iter().find(|a| a.path().is_ident("gff")) else {
            return Ok(None);
        };
        let ident = field
            .ident
            .clone()
            .ok_or_else(|| syn::Error::new(field.span(), "a declared field needs a name"))?;

        let parsed = attr.parse_args_with(Parsed::parse)?;

        Ok(Some(Self {
            ident,
            ty: field.ty.clone(),
            label: parsed.label,
            life: parsed.life,
            absent: parsed.absent.unwrap_or(Absent::Silent {
                why: "unexamined".to_owned(),
                substitute: None,
            }),
            required: parsed.required,
            omit: parsed.omit,
            range_int: parsed.range_int,
            wire: parsed.wire,
            list: parsed.list,
            optional: parsed.optional,
            container: parsed.container,
            element_id: parsed.element_id,
            from_siblings: parsed.from_siblings,
            manual_read: parsed.manual_read,
            manual_write: parsed.manual_write,
        }))
    }
}

/// The attribute body.
///
/// Hand-parsed rather than through `parse_nested_meta`, which takes only
/// identifier paths. Three of the corpus's labels are not Rust identifiers --
/// `Creature List` has a space in it -- so the label has to be able to arrive
/// as a string, and it leads because it is the one key every field carries.
struct Parsed {
    label: LitStr,
    life: Life,
    absent: Option<Absent>,
    required: bool,
    omit: Option<Omission>,
    range_int: Option<(Expr, Expr)>,
    wire: Option<Type>,
    list: Option<Type>,
    optional: Option<Type>,
    container: Option<String>,
    element_id: Option<ElementId>,
    from_siblings: bool,
    manual_read: bool,
    manual_write: bool,
}

impl Parsed {
    fn parse(input: syn::parse::ParseStream<'_>) -> syn::Result<Self> {
        let label = if input.peek(LitStr) {
            input.parse::<LitStr>()?
        } else {
            let ident: Ident = input.parse().map_err(|_| {
                input.error("a declared field names its GFF label first, bare or quoted")
            })?;
            LitStr::new(&ident.to_string(), ident.span())
        };

        let mut parsed = Self {
            label,
            life: Life::Unexamined,
            absent: None,
            required: false,
            omit: None,
            range_int: None,
            wire: None,
            list: None,
            optional: None,
            container: None,
            element_id: None,
            from_siblings: false,
            manual_read: false,
            manual_write: false,
        };

        while !input.is_empty() {
            input.parse::<syn::Token![,]>()?;
            if input.is_empty() {
                break;
            }
            let key: Ident = input.parse()?;
            let name = key.to_string();
            // A key takes a value only where it has one to take, so a fact
            // nobody has established is stated by naming it and stopping.
            let value = if input.peek(syn::Token![=]) {
                input.parse::<syn::Token![=]>()?;
                Some(input.parse::<Expr>()?)
            } else {
                None
            };
            parsed.absorb(&key, &name, value)?;
        }
        Ok(parsed)
    }

    fn absorb(&mut self, key: &Ident, name: &str, value: Option<Expr>) -> syn::Result<()> {
        let text = |value: Option<Expr>| -> syn::Result<String> {
            match value {
                Some(Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(found),
                    ..
                })) => Ok(found.value()),
                _ => Err(syn::Error::new_spanned(key, "this key takes a string")),
            }
        };
        // The denominator, not the value omitted at: a row means the label was
        // looked for across this many files and appeared in none of them.
        // One key per axis, with a form per variant. Two keys for one enum is
        // the split `omit` already had and had merged back.
        let element_id = |value: Option<Expr>| -> syn::Result<ElementId> {
            match value {
                Some(Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Int(found),
                    ..
                })) => Ok(ElementId::Fixed(found)),
                Some(Expr::Path(path)) if path.path.is_ident("positional") => {
                    Ok(ElementId::Positional)
                }
                Some(Expr::Path(path)) if path.path.is_ident("meaningful") => {
                    Ok(ElementId::Meaningful)
                }
                _ => Err(syn::Error::new_spanned(
                    key,
                    "this key takes the id every element carries, or `positional`, or `meaningful`",
                )),
            }
        };
        let named_type = |value: Option<Expr>| -> syn::Result<Type> {
            match value {
                Some(Expr::Path(path)) => Ok(Type::Path(syn::TypePath {
                    qself: path.qself,
                    path: path.path,
                })),
                _ => Err(syn::Error::new_spanned(key, "this key takes a type")),
            }
        };
        let bounds = |value: Option<Expr>| -> syn::Result<(Expr, Expr)> {
            match value {
                Some(Expr::Tuple(tuple)) if tuple.elems.len() == 2 => {
                    let mut elems = tuple.elems.into_iter();
                    let low = elems.next().expect("the tuple has two elements");
                    let high = elems.next().expect("the tuple has two elements");
                    Ok((low, high))
                }
                _ => Err(syn::Error::new_spanned(
                    key,
                    "this key takes an inclusive pair, as (low, high)",
                )),
            }
        };
        // One key with a form per omission test, rather than a key each: the
        // number is the population the test was measured across, never the
        // value the label is left out at.
        let omission = |value: Option<Expr>| -> syn::Result<Omission> {
            if let Some(Expr::Call(call)) = value {
                if let Expr::Path(path) = call.func.as_ref() {
                    let name = path.path.get_ident().map(ToString::to_string);
                    let mut args = call.args.iter();
                    // The population is always last, and `matches` puts the
                    // sibling it chains off in front of it.
                    let sibling = match args.len() {
                        2 => match args.next() {
                            Some(Expr::Lit(syn::ExprLit {
                                lit: syn::Lit::Str(label),
                                ..
                            })) => Some(label.clone()),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let (
                        Some(name),
                        Some(Expr::Lit(syn::ExprLit {
                            lit: syn::Lit::Int(files),
                            ..
                        })),
                    ) = (name, args.next())
                    {
                        if (name == "matches") == sibling.is_some() {
                            return Ok(Omission {
                                test: name,
                                sibling,
                                files: files.clone(),
                            });
                        }
                    }
                }
            }
            Err(syn::Error::new_spanned(
                key,
                "this key takes a test and its population, as audited_constant(2058) \
                 or matches(\"Charges\", 993)",
            ))
        };

        match name {
            "required" => self.required = true,
            // Separately overridable, because a field whose read is unusual
            // and whose write is an ordinary upsert should say that rather
            // than taking both by hand.
            // Says that a value is produced and deliberately not modelled
            // here, which is the one thing `not_a_constant` alone cannot say.
            "from_siblings" => self.from_siblings = true,
            "manual_read" => self.manual_read = true,
            "manual_write" => self.manual_write = true,
            "omit" => self.omit = Some(omission(value)?),
            // No float bounds key: nothing in the audit declares one, and a
            // key nothing reaches looks exactly like a key nothing needs.
            "range_int" => self.range_int = Some(bounds(value)?),
            // One Rust type, two wire encodings. A `bool` is a `UInt8` almost
            // everywhere and a `UInt16` once, so which one the file holds is a
            // fact about the field rather than about `bool`.
            "wire" => self.wire = Some(named_type(value)?),
            "list" => self.list = Some(named_type(value)?),
            "optional" => self.optional = Some(named_type(value)?),
            // A container the view declares but does not model. Its child
            // schema is empty because there is no child type to take one
            // from, and leaving the label out entirely would make an
            // unrecognised-field check fire on files that are correct.
            "container" => {
                let name = named_type(value)?;
                let name = quote_ident(&name);
                if name != "nested" && name != "list" {
                    return Err(syn::Error::new_spanned(
                        key,
                        "a container is `nested` or `list`",
                    ));
                }
                self.container = Some(name);
            }
            "element_id" => self.element_id = Some(element_id(value)?),
            "live" => self.life = Life::Live,
            "read_only_dead" => self.life = Life::ReadOnlyDead(text(value)?),
            "write_only_dead" => self.life = Life::WriteOnlyDead(text(value)?),
            "stamped" | "constructed" => {
                self.absent = Some(Absent::Resolves {
                    how: name.to_owned(),
                    value,
                });
            }
            "not_a_constant" | "undefined" | "unanswered" | "unexamined" => {
                self.absent = Some(Absent::Silent {
                    why: name.to_owned(),
                    substitute: value,
                });
            }
            _ => {
                return Err(syn::Error::new_spanned(
                    key,
                    "unrecognised key; one key per fact, and the facts are fixed",
                ))
            }
        }
        Ok(())
    }
}
