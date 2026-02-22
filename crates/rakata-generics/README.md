# rakata-generics

Higher-level typed wrappers around GFF-backed game resources.

## Scope

This crate builds on `rakata-formats` to provide structured, typed access to complex GFF resources. It handles the details of nested GFF struct conversion, defaulting behavior, and validation.

## Supported Types

- **`ARE`**: Area configuration and rooms.
- **`DLG`**: Dialogue trees (nodes, links, animations, stunt cameras).
- **`GIT`**: Game instance templates (module runtime state: placed creatures, doors, triggers, cameras, etc.).
- **`IFO`**: Module info (entry position, scripts, area list, expansion packs).
- **`UTC`**: Creature templates.
- **`UTD`**: Door templates.
- **`UTE`**: Encounter templates (spawn settings, creature lists).
- **`UTI`**: Item templates.
- **`UTM`**: Merchant/Store templates.
- **`UTP`**: Placeable templates.
- **`UTS`**: Sound templates.
- **`UTT`**: Trigger templates.
- **`UTW`**: Waypoint templates.

## Philosophy

- **Typed Models**: Field values are converted to appropriate Rust types (e.g., `bool` instead of `0`/`1` `BYTE`).
- **Loss-Aware**: Unknown fields or extended properties are preserved in a sidecar structure to ensure lossless roundtripping.
- **Canonical Defaults**: Default values match the vanilla engine behavior where applicable.
