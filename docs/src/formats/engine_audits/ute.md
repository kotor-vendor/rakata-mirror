# UTE — Encounter (2026-02-21)

**Functions**: `CSWSEncounter::LoadEncounter` (`0x00593830`, dispatcher), `ReadEncounterFromGff` (`0x00592430`, 3445 bytes), `ReadEncounterScriptsFromGff` (`0x00590820`, 567 bytes), `LoadEncounterSpawnPoints` (`0x00590410`, 364 bytes), `LoadEncounterGeometry` (`0x00590580`, 651 bytes)

`LoadEncounter` calls `ReadEncounterFromGff` then `ReadEncounterScriptsFromGff`, then sorts creature list by CR (bubble sort ascending) and logs creature resrefs. Also called by `LoadFromTemplate` (`0x00593a30`) which adds position/orientation override.

#### Engine Fields (30 scalar + 5 scripts + 5 lists)

**Identity**: `Tag` (CExoString — **lowercased on load** via SetTag), `LocalizedName` (CExoLocString).

**Spawn config**: `Active` (BYTE), `Reset` (BYTE), `ResetTime` (INT), `Respawns` (INT — stored as `max_spawns`), `SpawnOption` (INT), `MaxCreatures` (INT), `RecCreatures` (INT), `PlayerOnly` (BYTE), `Faction` (DWORD).

**Difficulty**: `DifficultyIndex` (INT, default -1), `Difficulty` (INT — **fallback only**: if `encdifficulty.2da` loaded, `DifficultyIndex` indexes "VALUE" column instead; `Difficulty` field only read when 2DA absent).

**Position**: `XPosition`/`YPosition`/`ZPosition` (FLOAT, default current position). Overridden by `LoadFromTemplate` position param when non-null.

**Scripts (5)**: `OnEntered`, `OnExit`, `OnHeartbeat`, `OnExhausted`, `OnUserDefined` — all CResRef.

**Runtime state**: `NumberSpawned` (INT), `HeartbeatDay`/`HeartbeatTime` (DWORD), `LastSpawnDay`/`LastSpawnTime` (DWORD), `LastEntered`/`LastLeft` (DWORD), `Started` (BYTE), `Exhausted` (BYTE), `CurrentSpawns` (INT), `CustomScriptId` (INT).

**Area tracking**: `AreaListMaxSize` (INT), `SpawnPoolActive` (FLOAT), `AreaPoints` (FLOAT).

**Lists**:
- `Geometry` — vertex list. Per entry: `X`/`Y`/`Z` (FLOAT, default 0.0). Added to object position. Requires ≥1 vertex; 0 vertices → error "Problem loading encounter with tag '%s'. It has geometry, but no vertices. Skipping." If Geometry list missing entirely AND called from template path, creates default 4-vertex box.
- `CreatureList` — creature templates. Per entry: `ResRef` (CResRef, default ""), `CR` (FLOAT, default 0.0), `SingleSpawn` (BYTE, default 0). Sorted by CR ascending after loading. Points-from-CR calculated per entry.
- `SpawnPointList` — spawn positions. Per entry: `X`/`Y`/`Z` (FLOAT, default 0.0), `Orientation` (FLOAT, default 0.0).
- `AreaList` — runtime object IDs. Per entry: `AreaObject` (DWORD, default 0). Capacity allocated from `AreaListMaxSize`.
- `SpawnList` — active spawn state. Per entry: `SpawnResRef` (CResRef, default ""), `SpawnCR` (FLOAT, default 0.0).

#### Behavioral Findings

- **Tag lowercased on load** via `CSWSObject::SetTag` (same as other types).
- **Difficulty 2DA derivation**: If `encdifficulty.2da` is loaded, engine looks up `DifficultyIndex` row, "VALUE" column → `this->difficulty`. The `Difficulty` GFF field is only read as a fallback when the 2DA is absent.
- **Geometry fallback**: When `Geometry` list is missing and called from template path (`param_4 != 0`), engine creates a default 4-vertex box centered on position.
- **Geometry validation**: 0 vertices in a present Geometry list → logs error and returns failure.
- **CreatureList sorting**: Bubble sort by CR ascending after all entries loaded.
- **AreaList capacity**: Allocated using `AreaListMaxSize`, not actual count — potential buffer overrun if `AreaListMaxSize` < actual count.

#### Toolset-Only Fields (not engine-read)

Common toolset fields appearing in UTE files: `TemplateResRef` (CResRef), `Comment` (CExoString), `PaletteID` (BYTE).

#### Linter Rules

1. `Difficulty` dead data when `DifficultyIndex` >= 0 and encdifficulty.2da would be loaded (info)
2. Empty `CreatureList` with `Active` = 1 → encounter won't spawn (warn)
3. 3 toolset fields not read by K1 engine (info)

---

