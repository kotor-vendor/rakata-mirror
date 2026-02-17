# Test Fixtures

This directory contains test data derived from the [PyKotor](https://github.com/NickHugi/PyKotor) project.

## Scope

- **Usage**: Consumed by workspace test code only.
- **License**: LGPL-3.0-or-later (see `THIRD_PARTY_NOTICES.md`).
- **Policy**: Fixture selection prioritizes validating canonical vanilla KotOR (K1) behavior.

## Inventory

| Fixture Path | Rust Consumer(s) | Purpose |
|---|---|---|
| `test.gff` | `rakata-formats/src/gff.rs` | GFF reader parity smoke test |
| `test.are` | `rakata-generics/src/are.rs` | ARE generic conversion/roundtrip fixture coverage |
| `test.utc` | `rakata-generics/src/utc.rs` | UTC generic conversion/roundtrip fixture coverage |
| `test.uti` | `rakata-generics/src/uti.rs` | UTI generic conversion/roundtrip fixture coverage |
| `test.erf` | `rakata-formats/src/erf.rs` | ERF parser/roundtrip validation |
| `capsule.mod` | `rakata-formats/src/erf.rs` | MOD flavor parsing coverage |
| `test.rim` | `rakata-formats/src/rim.rs` | RIM parser/roundtrip validation |
| `capsule.rim` | `rakata-formats/src/rim.rs` | Alternate RIM fixture coverage |
| `test_corrupted.rim` | `rakata-formats/src/rim.rs` | Corruption/error path tests |
| `k1_player.bif` | `rakata-formats/src/bif.rs` | BIF parser/entry-table coverage |
| `test.lip` | `rakata-formats/src/lip.rs` | LIP parser/roundtrip validation |
| `test_corrupted.lip` | `rakata-formats/src/lip.rs` | LIP error handling coverage |
| `test.ssf` | `rakata-formats/src/ssf.rs` | SSF parser/roundtrip validation |
| `n_ithorian.ssf` | `rakata-formats/src/ssf.rs` | Additional SSF fixture coverage |
| `test_corrupted.ssf` | `rakata-formats/src/ssf.rs` | SSF error handling coverage |
| `test.lyt` | `rakata-formats/src/lyt.rs` | LYT parser/roundtrip validation |
| `test_corrupted.lyt` | `rakata-formats/src/lyt.rs` | LYT error handling coverage |
| `test.vis` | `rakata-formats/src/vis.rs` | VIS parser/roundtrip validation |
| `test_corrupted.vis` | `rakata-formats/src/vis.rs` | VIS error handling coverage |
| `test.wok` | `rakata-formats/src/bwm.rs` | BWM/WOK parser/roundtrip validation |
| `zio006j.wok` | `rakata-formats/src/bwm.rs` | Additional WOK coverage |
| `textures/cube/cm_506ond.tga` | `rakata-formats/src/tga.rs` | TGA parser fixture coverage |
| `textures/lbl_menudarr.txi` | `rakata-formats/src/txi.rs` | TXI parser fixture coverage |
| `textures/cube/cm_506ond.txi` | `rakata-formats/src/txi.rs` | TXI parser fixture coverage |
| `test.git` | `rakata-save/tests/io_integration.rs` | Door/GIT parse priority test |
| `k1_same_git_test.git` | `rakata-save/tests/io_integration.rs` | Door/GIT parse priority test |

## Maintenance

- If adding new test code requires files from the upstream PyKotor corpus, copy them here and update this inventory.
- Ensure only required files are committed; prune unused assets.
