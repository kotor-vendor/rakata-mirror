# rakata-generics

Typed wrappers around GFF-backed K1 game resources.

## Scope

Builds on `rakata-formats` to expose the 13 GFF generic resource types as Rust structs. Handles nested struct conversion and defaulting that matches engine behavior. `from_gff` / `to_gff` are honest projections: the typed view roundtrips the fields it enumerates, and byte-exact preservation of unmodelled fields stays with the raw `Gff` tree from `rakata-formats`. Decoded views layer on top to surface engine semantics that raw integer fields hide.

## Supported Types

- **`ARE`**: Area configuration and rooms.
- **`DLG`**: Dialogue trees (nodes, links, animations, stunt cameras).
- **`GIT`**: Module runtime state (placed creatures, doors, triggers, cameras, etc.).
- **`IFO`**: Module info (entry position, scripts, area list, expansion packs).
- **`UTC`**: Creature templates.
- **`UTD`**: Door templates.
- **`UTE`**: Encounter templates (spawn settings, creature lists).
- **`UTI`**: Item templates.
- **`UTM`**: Merchant / Store templates.
- **`UTP`**: Placeable templates.
- **`UTS`**: Sound templates.
- **`UTT`**: Trigger templates.
- **`UTW`**: Waypoint templates.

## Decoded Views: Projection and Resolution

The `decoded` module provides resolver-backed views that interpret the raw integer fields the engine writes to disk. UTI and UTC are the first formats with decoded views; others follow the same shape as work progresses.

Decoded views split into two stages so cross-scope analysis (vanilla vs modded, save / module VFS scoping) is a first-class operation:

- `format.project(...) -> FormatProjection<'_>` -- file-native dispatch of list entries into typed variants. Cheap and scope-free; one projection feeds one or many resolutions. UTI's `project()` takes the `itempropdef.2da` it uses for property-kind dispatch; UTC's `project()` takes no context (per-list dispatch happens at resolve time).
- `projection.resolve(&mut TwoDaCache) -> FormatResolved<'_>` -- resolves the projection against a per-scope context, caching every 2DA cell the resolved view's query methods will read. All query methods on the resolved view are borrow-free `&self` reads.
- `format.resolve(&mut TwoDaCache) -> FormatResolved<'_>` -- single-scope shortcut equivalent to `project(...).resolve(...)`.

UTI's resolved view exposes `is_weapon`, `equip_slot_mask`, typed `DecodedProperty` iterators (`ability_bonuses`, `damage_bonuses`, `damage_immunities`), and `has_property_kind(filter)`. UTC's resolved view exposes scalar-id resolutions (`race_label`, `appearance_label`, `portrait_label`, `soundset_label`, `alignment`), typed `DecodedClass` access (`classes`, `total_level`, `has_class`, `is_force_user`, `is_droid`), typed `DecodedSpecialAbility` access (`special_abilities`), and equipment / inventory passthroughs.

A decoded view walks the relevant lists and ids against the user's actually-loaded 2DA tables, so mod-extended property kinds, classes, and subtypes surface correctly rather than getting dropped on the floor.

## Philosophy

- **Typed Models**: Field values become appropriate Rust types (e.g., `bool` instead of `0`/`1` `BYTE`).
- **Honest Projections**: Typed views model only the fields they enumerate. `from_gff` silently drops unmodelled fields and `to_gff` writes only the modelled ones. Anyone needing byte-exact preservation works with the raw `Gff` tree from `rakata-formats`; see the [Typed Views and Raw GFF](https://synchro.codeberg.page/rakata/architecture.html#typed-views-and-raw-gff) architecture section for the rule and the choose-which-layer guidance.
- **Canonical Defaults**: Default values match vanilla K1 behavior where applicable.
