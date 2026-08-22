//! Parsing one declared field into the facts it carries.
//!
//! One attribute key per fact, positionless and optional. A field with nothing
//! established says so by leaving keys off rather than by writing a placeholder
//! into each.

use syn::spanned::Spanned;
use syn::{Expr, Field, Ident, LitInt, LitStr, Type};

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
    Resolves { how: String, value: Expr },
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
    /// How many files the omission was measured across, where one is declared.
    pub omit_at_default: Option<LitInt>,
    /// Inclusive integer bounds the engine clamps a read value into.
    pub range_int: Option<(Expr, Expr)>,
    /// The read is hand-written on the view, so generate everything but it.
    pub manual_read: bool,
    /// The write is hand-written on the view, so generate everything but it.
    pub manual_write: bool,
}

impl Declared {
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
            omit_at_default: parsed.omit_at_default,
            range_int: parsed.range_int,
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
    omit_at_default: Option<LitInt>,
    range_int: Option<(Expr, Expr)>,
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
            omit_at_default: None,
            range_int: None,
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
        let required_value = |value: Option<Expr>| -> syn::Result<Expr> {
            value.ok_or_else(|| syn::Error::new_spanned(key, "this key takes a value"))
        };
        // The denominator, not the value omitted at: a row means the label was
        // looked for across this many files and appeared in none of them.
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
        let population = |value: Option<Expr>| -> syn::Result<LitInt> {
            match value {
                Some(Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Int(found),
                    ..
                })) => Ok(found),
                _ => Err(syn::Error::new_spanned(
                    key,
                    "this key takes the number of files the omission was measured across",
                )),
            }
        };

        match name {
            "required" => self.required = true,
            // Separately overridable, because a field whose read is unusual
            // and whose write is an ordinary upsert should say that rather
            // than taking both by hand.
            "manual_read" => self.manual_read = true,
            "manual_write" => self.manual_write = true,
            "omit_at_default" => self.omit_at_default = Some(population(value)?),
            // No float bounds key: nothing in the audit declares one, and a
            // key nothing reaches looks exactly like a key nothing needs.
            "range_int" => self.range_int = Some(bounds(value)?),
            "live" => self.life = Life::Live,
            "read_only_dead" => self.life = Life::ReadOnlyDead(text(value)?),
            "write_only_dead" => self.life = Life::WriteOnlyDead(text(value)?),
            "stamped" | "constructed" => {
                self.absent = Some(Absent::Resolves {
                    how: name.to_owned(),
                    value: required_value(value)?,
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
