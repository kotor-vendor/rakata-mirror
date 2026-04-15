# UTT — Trigger (2026-02-21)

**Functions**: `CSWSTrigger::LoadTrigger` (`0x0058da80`), `SaveTrigger` (`0x0058e660`), `LoadFromTemplate` (`0x0058ee06`), `CSWSArea::LoadTriggers` (`0x0050a600`), `LoadTriggerGeometry` (`0x0058d060`)

#### Engine Fields (28 scalar + Geometry list + 6 pos/orient)

**Identity/Interaction**: `Tag` (CExoString), `LocalizedName` (CExoLocString), `Faction` (DWORD, 0), `Cursor` (BYTE, 0), `KeyName` (CExoString), `PortraitId` (WORD, 0xFFFF — dual-path), `Portrait` (CResRef, if PortraitId ≥ 0xFFFE).

**Scripts (7)**: ScriptHeartbeat, ScriptOnEnter, ScriptOnExit, ScriptUserDefine, OnTrapTriggered, OnDisarm, OnClick — all CResRef.

**Trap**: `TrapType` (BYTE), `TrapOneShot` (BYTE), `TrapDisarmable` (BYTE, 0), `TrapDetectable` (BYTE, 0). `DisarmDCMod`/`DetectDCMod` are 2DA-derived, NOT from GFF.

**Transition**: `LinkedTo` (CExoString), `LinkedToFlags` (BYTE, 0), `LinkedToModule` (CResRef), `AutoRemoveKey` (BYTE, 0), `TransitionDestination` (CExoLocString).

**Other**: `Type` (INT, 0), `HighlightHeight` (FLOAT, 0.1), `LoadScreenID` (WORD, 0), `SetByPlayerParty` (BYTE), `CreatorId` (DWORD, 0x7f000000).

**Geometry list**: `PointX`/`PointY`/`PointZ` (FLOAT) as position-relative offsets. Rotation applied when orientation loaded from template.

#### Behavioral Findings

- **OnClick default quirk**: Default initialized from `scripts[1]` (OnEnter slot), not `scripts[6]`. Likely engine copy-paste bug — OnClick defaults to OnEnter value.
- **OnTrapTriggered 2DA fallback**: If null/empty/`"default"`, engine looks up `traps.2da[TrapType].TrapScript`.
- **Type affects runtime**: Type==1 → transition flag + cursor=1; Type==2 → is_trap + cursor=0.
- **HighlightHeight**: Only applied if >0.0 (default 0.1).
- **Geometry rotation**: On template load, vertices rotated from old to new orientation via quaternion math.
- **Context-conditional fields**: `LinkedTo`, `LinkedToModule`, `AutoRemoveKey`, `Tag`, `Faction` only assigned when loading from GIT.

#### Rust Model Assessment

**3 gaps**: `LinkedToModule` (CResRef), `TransitionDestination` (CExoLocString), `SetByPlayerParty` (BYTE) — all engine-read but not typed. Pass through via `source_root`.

**Toolset-only fields in model**: `TrapDetectDC`/`DisarmDC` (engine derives from 2DA), `TrapFlag` (engine derives from Type), `PartyRequired` (never read).

**Not read by engine**: `TemplateResRef`, `Comment`, `PaletteID`.

#### Linter Rules

1. `TrapType` should index into traps.2da
2. OnTrapTriggered empty/"default" → auto-resolves from 2DA (info)
3. `TrapDetectDC`/`DisarmDC` in GFF are ignored — dead data warning
4. `TrapFlag==1` but `Type!=2` → engine won't treat as trap (warn)
5. `Type==1` (transition) should have meaningful `LinkedTo`/`LinkedToModule`/`TransitionDestination`
6. `HighlightHeight` should be >0.0 (engine ignores ≤0.0, uses 0.1)
7. `PartyRequired` is dead data
8. Geometry should have ≥3 vertices
9. Portrait vs PortraitId dual-path — if PortraitId <0xFFFE, Portrait is ignored

---

