# Engine Evidence Notes

This directory contains Ghidra-derived engine evidence used to lock canonical
vanilla KotOR (K1) behavior for all format implementations. All evidence is
from `swkotor.exe` (K1 GOG build).

**Policy**: Code is written from these evidence notes, not from decompilation
output. See [CONTRIBUTING.md](../CONTRIBUTING.md) for the clean room policy.

## Format Evidence

| File | Scope |
|------|-------|
| [resource_system.md](resource_system.md) | TXI sidecar lookup, KEY/BIF resolution, module loading |
| [texture_formats.md](texture_formats.md) | TPC, DDS, TGA, TXI |
| [archive_formats.md](archive_formats.md) | BIF, KEY, ERF, RIM |
| [gff.md](gff.md) | GFF binary write path |
| [text_data_formats.md](text_data_formats.md) | 2DA, TLK, VIS, LYT, LTR |
| [audio_formats.md](audio_formats.md) | WAV, LIP, SSF |
| [walkmesh.md](walkmesh.md) | BWM binary and ASCII |
| [save_game.md](save_game.md) | Save paths, party table |

## Type Audits & Model Formats

| File | Scope |
|------|-------|
| [gff_type_audits.md](gff_type_audits.md) | Phase 0 engine audits for 13 GFF types (UTW, UTM, UTS, UTT, UTI, UTD, UTP, UTC, ARE, UTE, GIT, DLG, IFO) |
| [mdl_mdx.md](mdl_mdx.md) | Full MDL/MDX binary spec -- loading pipeline, node types, controllers, mesh layout, MDX data, in-game testing |

## Standalone Reference

| File | Scope |
|------|-------|
| [mesh_derived_fields.md](mesh_derived_fields.md) | TriMesh derivable/computed field catalogue for model editing |
