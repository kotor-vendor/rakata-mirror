//! Resolving a field route against the schemas that actually exist.
//!
//! The route type lives a crate down and cannot see a view from there, so the
//! check that it agrees with the fourteen declarations belongs here.

use rakata_formats::schema::{routes_in, FieldRoute, HasSchema, RouteError, Shape};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

fn route(text: &str) -> FieldRoute {
    text.parse().expect("the test's own route parses")
}

/// The arrival check. Every route the walk emits has to resolve back to the
/// field it was emitted for, across every view.
///
/// Without this the resolver could agree with nothing and still pass its own
/// unit tests, because those supply the schema they check against. This makes
/// the two halves check each other: the walk says what is there, resolution
/// says it can find it, and a disagreement is one of them being wrong.
#[test]
fn every_route_a_view_declares_resolves_to_the_field_it_came_from() {
    fn check<T: HasSchema>(view: &str) -> usize {
        let routes = routes_in::<T>();
        assert!(!routes.is_empty(), "{view}: the walk found no fields");
        for (route, field) in &routes {
            // `entries_in` rather than `field_in`, because a route ending
            // inside a split can name a label both arms declare and the walk
            // emits one route per entry. What has to hold is that resolution
            // finds the entry the walk emitted, not that it finds exactly one.
            match route.entries_in::<T>() {
                Ok(resolved) => assert!(
                    resolved.iter().any(|found| std::ptr::eq(*found, *field)),
                    "{view}: `{route}` resolved without the field it names"
                ),
                Err(error) => panic!("{view}: `{route}` does not resolve: {error}"),
            }
        }
        routes.len()
    }

    let total = check::<Are>("Are")
        + check::<Dlg>("Dlg")
        + check::<Fac>("Fac")
        + check::<Git>("Git")
        + check::<Ifo>("Ifo")
        + check::<Utc>("Utc")
        + check::<Utd>("Utd")
        + check::<Ute>("Ute")
        + check::<Uti>("Uti")
        + check::<Utm>("Utm")
        + check::<Utp>("Utp")
        + check::<Uts>("Uts")
        + check::<Utt>("Utt")
        + check::<Utw>("Utw");
    assert!(
        total > 1000,
        "the walk reached {total} fields, which is too few to have covered the views"
    );
}

/// A route into a list element, which is the shape a panel binding a creature
/// in an area needs.
#[test]
fn a_route_reaches_through_a_list_into_its_elements() {
    let route = route("Creature List[].TemplateResRef");
    let field = route
        .field_in::<Git>()
        .expect("a saved creature carries a template resref");
    assert_eq!(field.label.as_str(), "TemplateResRef");
    assert_eq!(
        route.at(&[3]).expect("one index").to_string(),
        "Creature List[3].TemplateResRef"
    );
}

/// A route into a nested struct, which is the other container shape.
#[test]
fn a_route_reaches_into_a_nested_struct() {
    let field = route("AreaProperties.AmbientSndDay")
        .field_in::<Git>()
        .expect("a GIT carries area properties");
    assert!(matches!(field.shape, Shape::Scalar(_)));
}

/// A route naming a label no view declares points at nothing and would report
/// nothing, which is what resolution exists to stop.
#[test]
fn a_route_naming_a_label_the_schema_does_not_have_is_refused() {
    assert!(matches!(
        route("HitPoints").field_in::<Utw>(),
        Err(RouteError::NoSuchField { .. })
    ));
    assert!(matches!(
        route("Creature List[].NoSuchLabel").field_in::<Git>(),
        Err(RouteError::NoSuchField { .. })
    ));
}

/// The three shape mistakes, each named rather than folded into one "bad
/// route": indexing something that is not a list, descending past a scalar,
/// and stopping at an element without naming a field of it.
#[test]
fn a_route_that_disagrees_with_the_shape_says_which_way() {
    assert!(matches!(
        route("AreaProperties[].AmbientSndDay").field_in::<Git>(),
        Err(RouteError::NotAList { .. })
    ));
    assert!(matches!(
        route("Creature List[].TemplateResRef.Deeper").field_in::<Git>(),
        Err(RouteError::NotAStruct { .. })
    ));
    assert!(matches!(
        route("Creature List[]").field_in::<Git>(),
        Err(RouteError::NamesNoField { .. })
    ));
}

/// No struct may declare the same label twice across its parts.
///
/// A flattened block exists so a set of labels has one declaration; restating
/// one in the parent puts it in the schema twice, which double-counts it in
/// every audit driven off the schema and leaves a route naming it ambiguous.
/// Asserted as absence rather than reconciled, because two entries for one
/// label is the thing to remove.
#[test]
fn no_struct_declares_a_label_twice_across_its_parts() {
    fn duplicates(parts: &[&'static [rakata_formats::schema::Field]]) -> Vec<String> {
        let mut seen: Vec<&str> = Vec::new();
        let mut twice = Vec::new();
        for part in parts {
            for field in *part {
                let label = field.label.as_str();
                if seen.contains(&label) {
                    twice.push(label.to_owned());
                } else {
                    seen.push(label);
                }
            }
        }
        twice
    }

    fn check<T: HasSchema>(view: &str, found: &mut Vec<String>) {
        for label in duplicates(T::parts()) {
            found.push(format!("{view}: the root declares `{label}` twice"));
        }
        for (route, field) in routes_in::<T>() {
            let parts = match field.shape {
                Shape::Struct { fields } => fields,
                Shape::List { element, .. } => element,
                Shape::Scalar(_) => continue,
            };
            for label in duplicates(parts) {
                found.push(format!("{view}: `{route}` declares `{label}` twice"));
            }
        }
    }

    let mut found = Vec::new();
    check::<Are>("Are", &mut found);
    check::<Dlg>("Dlg", &mut found);
    check::<Fac>("Fac", &mut found);
    check::<Git>("Git", &mut found);
    check::<Ifo>("Ifo", &mut found);
    check::<Utc>("Utc", &mut found);
    check::<Utd>("Utd", &mut found);
    check::<Ute>("Ute", &mut found);
    check::<Uti>("Uti", &mut found);
    check::<Utm>("Utm", &mut found);
    check::<Utp>("Utp", &mut found);
    check::<Uts>("Uts", &mut found);
    check::<Utt>("Utt", &mut found);
    check::<Utw>("Utw", &mut found);
    found.sort();
    found.dedup();
    assert!(found.is_empty(), "{}", found.join("\n"));
}
