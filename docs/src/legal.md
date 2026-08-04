# Legal & Compliance

**Disclaimer:** We aren't lawyers! The following information references specific legal statutes regarding software interoperability and reverse engineering simply to clearly demonstrate our commitment to strictly lawful development.

## Project Intent

**Rakata** is an open-source research project and software library strictly designed to build **interoperability** with the data formats used by *Star Wars: Knights of the Old Republic* (KOTOR).

* **Our Goal:** We want to empower users to access, read, edit, and safely modify their own legally purchased game files on modern operating systems using open-source tools.
* **No DRM Circumvention:** This project completely avoids the game executable. We do **not** bypass, strip, or defeat any Digital Rights Management (DRM) or software encryption. We solely parse static data files (like `.rim`, `.bif`, and `.mdl` files) for the pure purpose of compatibility.
* **No Pirated Assets:** This repository does **not** contain, distribute, or host any copyrighted game assets (art, sound, proprietary code, or binaries) owned by the original rights holders. You must supply your own legally obtained copy of the game to do anything useful with this software.

## Legal Basis for Reverse Engineering

This project operates under the specific "Interoperability" exceptions provided by copyright law in major jurisdictions:

### 🇨🇦 Canada (Jurisdiction of Maintainer)
Under the **Copyright Act (R.S.C., 1985, c. C-42)**, this project relies on **Section 30.61**, which permits the reproduction of a computer program for the purpose of:
> * (a) obtaining information that is necessary to allow the computer program to be compatible with another computer program; or
> * (b) correcting errors in the computer program.

### 🇺🇸 United States
Under the **Digital Millennium Copyright Act (DMCA)**, this project operates under the **17 U.S.C. § 1201(f)** exception for **Reverse Engineering**, which states:
> * (1) ... a person who has lawfully obtained the right to use a copy of a computer program may circumvent a technological measure... for the sole purpose of identifying and analyzing those elements of the program that are necessary to achieve interoperability of an independently created computer program with other programs...

### 🇪🇺 European Union (Host Jurisdiction - Codeberg)
Under **Directive 2009/24/EC** (Legal Protection of Computer Programs), this project adheres to **Article 6 (Decompilation)**, which allows for the reproduction of code and translation of its form when:
> * (a) these acts are performed by the licensee or by another person having a right to use a copy of a program...
> * (b) the information necessary to achieve interoperability has not previously been readily available...
> * (c) these acts are confined to the parts of the original program which are necessary to achieve interoperability.

## Acknowledgements

Portions of the initial file format logic were originally derived from research by the awesome [PyKotor](https://github.com/PyKotor/PyKotor) project (licensed under LGPL-3.0-or-later) and verified against original game binaries using clean-room reverse engineering techniques (via Ghidra and ret-sync).

### Transcribed material in the MDL surface

Most of our referencing of other tools is behavioural: we observe what they emit so our output round-trips through them, which is the ordinary practice described in [Contributing](contributing.md#clean-room-implementation) and needs no special mention. A smaller set is different in kind, being content taken across rather than behaviour observed, and it is named here because that distinction is the one worth being honest about.

This list is the result of sweeping every reference to mdledit, kotorblender, reone, mdlops, xoreos and PyKotor across the source and the manual, rather than of noticing things in passing.

| Project | What was taken | Where it lives |
|---|---|---|
| **mdledit** | The eight classification name strings, from `ReturnClassificationName` | `mdl/ascii_names.rs` -- **unattestable, see below** |
| ~~mdledit~~ | ~~The inverted-counter formula~~ | **Removed.** Re-derived from the corpus, which also showed the borrowed version wrong above counter 299. |
| ~~mdledit~~ | ~~The mesh write-order sequence~~ | **Removed.** Re-derived from the corpus, which agrees and adds a contiguity claim the borrowed version did not make. |
| **kotorblender** | Identifier names used as our own field names: `off_saber_verts`, `off_saber_uv`, `off_saber_normals`, `inv_count1`, `inv_count2` | `mdl/types.rs`, `mdl/reader.rs`, `mdl/mod.rs` |
| **reone** | The saber-segment constants cited when establishing the fixed 176-vertex blade | `mdl/mod.rs` |

**The controller tables that this note used to be about are closed.** All 58 controller codes and their name strings are now traced directly from `swkotor.exe`, from four named functions covering the base node, emitters, lights and meshes. The set is closed rather than sampled: every call site of the three controller-registration routines in the whole binary falls inside those four, so no other node type has a vocabulary of its own. `mdl/ascii_names.rs` records the trace address against each table. That dependency no longer exists, which is why this note has been re-aimed rather than deleted.

### The three projects are in different positions

**mdledit** (by bead-v, [source](https://bitbucket.org/bead-v/mdledit/src/master/)) states no licence at all: no licence file, and no licence text in any source header. We are not treating that silence as a grant, and it cannot be settled upstream either, since the author has been out of contact for years. The values concerned are facts about the KotOR MDL format rather than anything mdledit invented, but we would rather remove a dependency than reason our way to a comfortable conclusion about someone else's work.

Two of the three items have since been removed by re-deriving them from the retail model corpus, which is the remedy this note called for. Re-derivation earned its keep on the first: the borrowed formula turned out to be wrong above a counter of 299, so what looked like a provenance chore was also a defect.

**The remaining item cannot be removed the same way, and the reason is a fact about the engine rather than a shortage of effort.** `swkotor.exe` carries no ASCII name for any classification bit -- no such string anywhere, no adjacent table of eight, and the words that do occur belong to unrelated subsystems. So these eight strings are tool-side vocabulary with nothing on the engine side to compare them against. Re-derivation from this binary is not available, in either direction: not corroboration, not a discrepancy. The numeric values and their bit semantics are independently ours, attested against retail models; only the human-readable names are borrowed, and they are unattestable rather than pending.

**kotorblender** and **reone** are the opposite case, and the reasoning above does not carry over to them. Both publish terms. reone is GPL-3.0. KotorBlender exists as two maintained forks: [ndixUR's](https://github.com/ndixUR/kotorblender), carrying GPL-2.0-or-later inherited from NeverBlender, and [seedhartha's](https://github.com/seedhartha/kotorblender), GPL-3.0-or-later. Our citations do not record which fork was read, and that is worth fixing, though it does not change the outcome: every one of those licences is compatible with this project's own GPL-3.0-or-later.

So for these two the obligation is **acknowledgement rather than removal**, and this section is that acknowledgement. We are not lawyers and this is not legal advice; if either author would prefer different handling, we would rather hear it and act on it than defend a position.

### What is *not* in the list above

Extensive behavioural referencing that stays behavioural, and is called out here so the absence is not mistaken for an oversight. Our ASCII writer matches mdledit's field ordering and formatting conventions so files round-trip through it. Our reader tolerates node orderings that mdlops and PyKotor produce. Cross-checks against kotorblender's reader confirmed several offsets that were independently traced. `models/mesh_derived_fields.md` compares how six tools each handle the same ambiguous fields, which is documentation *about* those tools rather than anything taken from them. And where xoreos has a name for a field we also model, the page says so as attribution while our own identifier stays our own.

* This project is open-source and licensed under **GPL-3.0-or-later**.
* *Star Wars: Knights of the Old Republic* is a trademark of its respective owners. This passion project is not affiliated with, endorsed by, or connected to Bioware, LucasArts, or Disney in any way.
