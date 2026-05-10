# rakata

Facade crate that re-exports the workspace ecosystem under one namespace.

## Scope

A convenience for downstream consumers that want the whole stack without picking individual crates. Each module corresponds to one library crate:

```rust
use rakata::core::ResRef;
use rakata::extract::Resolver;
use rakata::formats::read_gff_from_bytes;
use rakata::generics::Uti;
```

## Re-exports

- **`rakata::core`** -- `rakata-core`
- **`rakata::extract`** -- `rakata-extract`
- **`rakata::formats`** -- `rakata-formats`
- **`rakata::generics`** -- `rakata-generics`

`rakata-lint` and `rakata-save` are not re-exported here -- they are higher-level / more specialized concerns and consumers that need them depend on those crates directly.
