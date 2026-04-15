# UTC — Creature (2026-02-21)

**Functions**: `CSWSCreatureStats::ReadStatsFromGff` (`0x005afce0`, 7835 bytes), `CSWSCreature::LoadCreature` (`0x00500350`), `ReadScriptsFromGff` (`0x004ebf20`), `ReadItemsFromGff` (`0x004ffda0`), `CSWSCreatureStats::ReadSpellsFromGff` (`0x005aeb30`), `SaveStats` (`0x005b1b90`), `SaveCreature` (`0x00500610`)

Most complex generic type — split across 5 load functions.

#### Engine Fields

**ReadStatsFromGff scalars (57)**: `FirstName`/`LastName`/`Description` (LocString), `IsPC` (BYTE), `Tag` (CExoString), `Conversation` (CResRef), `Interruptable` (BYTE), `Age` (INT), `Gender` (BYTE, clamped max 4), `StartingPackage` (BYTE), `Race` (BYTE, validated against row count — fatal error 0x5f4 if invalid), `Subrace` (CExoString), `SubraceIndex` (BYTE), `Deity` (CExoString), `Str`/`Dex`/`Int`/`Wis`/`Con`/`Cha` (BYTE, mod computed immediately), `NaturalAC` (BYTE), `SoundSetFile` (WORD), `Gold` (DWORD, conditional), `Invulnerable` (BYTE, default=plot), `Plot` (BYTE, only if Invulnerable not found), `Min1HP` (BYTE), `PartyInteract` (BYTE), `NotReorienting` (BYTE, inverted logic), `Disarmable` (BYTE), `Experience` (DWORD), `PortraitId` (WORD, 0xFFFF — dual-path), `Portrait` (CResRef), `GoodEvil` (BYTE, clamped max 100), `Color_Skin`/`Color_Hair`/`Color_Tattoo1`/`Color_Tattoo2` (BYTE), `Phenotype` (INT → byte), `Appearance_Type` (WORD), `Appearance_Head` (BYTE, forced to 1 if 0), `DuplicatingHead`/`UseBackupHead` (BYTE), `FactionID` (WORD), `ChallengeRating` (FLOAT), `AIState` (INT → ushort), `BodyBag` (BYTE), `PerceptionRange` (BYTE, 0xb, NPC-only 2DA chain), `willbonus`/`fortbonus`/`refbonus` (SHORT), `HitPoints`/`ForcePoints`/`CurrentHitPoints`/`CurrentForce` (SHORT), `SkillPoints` (WORD), `MovementRate` (BYTE, fallback to `WalkRate` INT).

**Tail/Wings**: Zeroed (set to 0), NOT read from GFF.

**LoadCreature fields (13)**: `AreaId`, `DetectMode`, `StealthMode`, `CreatureSize` (INT, 3), `IsDestroyable`/`IsRaiseable`/`DeadSelectable` (BYTE, 1), `AmbientAnimState` (BYTE, special remap), `Animation` (INT, 10000), `CreatnScrptFird`, `PM_IsDisguised`, `PM_Appearance` (conditional), `Listening`.

**Scripts (14)**: ScriptHeartbeat, ScriptOnNotice, ScriptSpellAt, ScriptAttacked, ScriptDamaged, ScriptDisturbed, ScriptEndRound, ScriptDialogue, ScriptSpawn, ScriptRested, ScriptDeath, ScriptUserDefine, ScriptOnBlocked, ScriptEndDialogue.

**Lists**: `ClassList` (Class INT + ClassLevel SHORT + SpellsPerDayList; capped at 2 classes; duplicate class_ids → fatal error 0x5f7), `LvlStatList` (PC only), `FeatList` (Feat WORD), `SkillList` (Rank BYTE ×8), `SpecAbilityList` (Spell WORD + SpellFlags BYTE + SpellCasterLevel BYTE), `Equip_ItemList`/`ItemList`.

#### Behavioral Findings

- **Invulnerable→Plot fallback**: Same chain as UTD/UTP.
- **Gender clamped max 4**.
- **Race validated** against race_row_count — fatal error if invalid.
- **GoodEvil clamped max 100**.
- **Appearance_Head** forced to 1 if 0.
- **Class count capped at 2**; duplicate class_ids → fatal error.
- **MovementRate→WalkRate fallback**: If MovementRate absent, reads `WalkRate` (INT) instead.
- **PerceptionRange**: NPC-only 2DA lookup chain (appearance→PERCEPTIONDIST→ranges); failure → fatal error 0x5f5.
- **SaveWill/SaveFortitude are COMPUTED** — engine reads `willbonus`/`fortbonus`, not these.
- **AmbientAnimState remap**: Values 3/4 forced to 0xe for specific animation IDs.

#### Rust Model Assessment

**17 toolset/K2 superset fields**: `Comment`, `TemplateResRef`, `SaveWill`/`SaveFortitude` (computed), `Morale`/`MoraleRecovery`/`MoraleBreakpoint` (K2), `PaletteID`, `BodyVariation`/`TextureVar`, `BlindSpot`/`MultiplierSet`, `NoPermDeath`/`IgnoreCrePath`/`Hologram`/`WillNotRender`, `LawfulChaotic` (NWN).

**15 engine-read fields missing from typed model**: `Age`, `StartingPackage`, `Gold`, `Invulnerable`, `Experience`, `Color_Skin`/`Color_Hair`/`Color_Tattoo1`/`Color_Tattoo2`, `Appearance_Head`, `DuplicatingHead`, `UseBackupHead`, `AIState`, `SkillPoints`, `MovementRate`. All pass through via `source_root`.

**Type mismatch**: `SaveWill`/`SaveFortitude` in model read GFF fields the engine NEVER reads (engine reads `willbonus`/`fortbonus` instead).

#### Linter Rules

1. `Race` ≥ race_row_count → fatal
2. Duplicate class_ids in ClassList → fatal
3. `Gender` > 4 → clamped (warn)
4. `GoodEvil` > 100 → clamped (warn)
5. `Appearance_Head` == 0 → forced to 1 (warn)
6. Class count > 2 → third ignored (warn)
7. Invulnerable fallback (info)
8. MovementRate fallback (info)
9. PerceptionRange lookup failure → fatal 0x5f5
10. 17 toolset fields never read by K1 (info)
11. `SaveWill`/`SaveFortitude` ignored by engine — dead data

---

