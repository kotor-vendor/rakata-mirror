//! The derive behind `rakata-formats`' typed GFF views.
//!
//! Consumers never name this crate. `rakata-formats` re-exports
//! [`GffModel`](macro@GffModel) unconditionally, so a view writes
//! `#[derive(GffModel)]` and nothing else.
//!
//! # The seven facts a field carries
//!
//! The attribute vocabulary is not a list of features. It is one key per fact,
//! and the facts came first:
//!
//! 1. **Its label.** What the container calls it. The only positional
//!    argument, because every field has one and it is never in doubt.
//! 2. **Its shape.** Whether a scalar sits under the label, a struct, or a
//!    list, and for a list how an element's struct id is decided. Read from
//!    the declared Rust type, so it is usually written nowhere.
//! 3. **Its liveness.** What the engine does with it, in each direction, with
//!    the finding cited.
//! 4. **Its absent-value.** What the engine holds when a file omits the
//!    label, with the finding cited.
//! 5. **Whether it is required.** Whether absence costs more than a default.
//! 6. **Its constraint.** What range the engine accepts.
//! 7. **Its omission.** Whether this writer stops emitting at a value, on
//!    what condition, against how many files.
//!
//! Everything else a schema entry holds is derived rather than declared. The
//! reader's substitute is the clearest case: it exists exactly when this
//! derive generates the reader, so a field whose codec is hand-written cannot
//! claim one, and that is a property of the grammar rather than a rule
//! somebody has to remember.
//!
//! # Why the shape is one fact and not three
//!
//! The vocabulary this replaced spelled the shape across a type column and a
//! children column, with no room at all for a list's element struct id or for
//! a field whose element schema is chosen at run time. Treating the shape as
//! one fact is what stops each of those costing another struct field: it is a
//! variant, not a column.

mod model;
mod model_field;

/// Derives `Default`, the reader, the writer and the schema for a GFF struct.
///
/// See the [crate docs](self) for the vocabulary. Errors are reported at the
/// span of the offending field or attribute rather than at the derive.
#[proc_macro_derive(GffModel, attributes(gff, gff_entry, gff_manual_element))]
pub fn derive_gff_model(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    model::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
