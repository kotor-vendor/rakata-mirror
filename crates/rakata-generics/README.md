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

## Philosophy

- **Typed Models**: Field values become appropriate Rust types (e.g., `bool` instead of `0`/`1` `BYTE`).
- **Honest Projections**: Typed views model only the fields they enumerate. `from_gff` silently drops unmodelled fields and `to_gff` writes only the modelled ones. Anyone needing byte-exact preservation works with the raw `Gff` tree from `rakata-formats`; see the [Typed Views and Raw GFF](https://synchro.codeberg.page/rakata/architecture.html#typed-views-and-raw-gff) architecture section for the rule and the choose-which-layer guidance.
- **Canonical Defaults**: Default values match vanilla K1 behavior where applicable.
