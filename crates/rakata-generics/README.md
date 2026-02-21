# rakata-generics

Higher-level typed wrappers around GFF-backed game resources.

## Scope

This crate builds on `rakata-formats` to provide structured, typed access to complex GFF resources. It handles the details of nested GFF struct conversion, defaulting behavior, and validation.

## Supported Types

- **`ARE`**: Area configuration and rooms.
- **`UTC`**: Creature templates.
- **`UTI`**: Item templates.
- **`UTP`**: Placeable templates.
- **`UTD`**: Door templates.
- **`UTM`**: Merchant/Store templates.
- **`UTS`**: Sound templates.
- **`UTT`**: Trigger templates.
- **`UTW`**: Waypoint templates.

## Philosophy

- **Typed Models**: Field values are converted to appropriate Rust types (e.g., `bool` instead of `0`/`1` `BYTE`).
- **Loss-Aware**: Unknown fields or extended properties are preserved in a sidecar structure to ensure lossless roundtripping.
- **Canonical Defaults**: Default values match the vanilla engine behavior where applicable.
