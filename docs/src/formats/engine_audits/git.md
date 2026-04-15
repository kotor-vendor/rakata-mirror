# GIT — Game Instance Template (2026-02-21)

**Functions**: `CSWSArea::LoadGIT` (`0x0050dd80`, 549 bytes) — root fields + dispatch to 13 list/struct loaders:
`LoadCreatures` (`0x00504a70`), `LoadItems` (`0x00504de0`), `LoadDoors` (`0x0050a0e0`),
`LoadPlaceables` (`0x0050a7b0`), `LoadWaypoints` (`0x00505360`), `LoadSounds` (`0x00505560`),
`LoadTriggers` (`0x0050a350`), `LoadStores` (`0x005057a0`), `LoadEncounters` (`0x00505060`),
`LoadAreaEffects` (`0x00505af0`), `LoadProperties` (`0x00507490`), `LoadMaps` (`0x00505da0`),
`LoadPlaceableCameras` (`0x00505eb0`), `CSWSAmbientSound::Load` (`0x005c95f0`).

`LoadGIT` reads 3 root scalars, zeroes weather on interior areas, then dispatches to all 13 sub-loaders. Each object-list loader iterates entries by struct type, reads GIT-specific placement fields, then delegates to the per-type Load function (already audited in Phase 0). `UseTemplates` controls whether entries contain inline data or template references.

#### Root Fields (3 scalars)

- `CurrentWeather` (BYTE, default 0) — **zeroed to 0xFF on interior areas**
- `WeatherStarted` (BYTE, default 0) — **zeroed to 0 on interior areas**
- `UseTemplates` (BYTE, default 0) — controls template-reference vs inline-data loading

#### Object Instance Lists (10 lists)

Each list entry has GIT-specific placement fields. Template fields (read by LoadCreature, LoadDoor, etc.) are already documented in their respective Phase 0 entries.

**"Creature List"** (struct type 4):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0),
`XOrientation`/`YOrientation`/`ZOrientation` (FLOAT, 0.0).
Position adjusted by `ComputeSafeLocation`.

**"List"** [Items] (struct type 0):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0),
`XOrientation`/`YOrientation`/`ZOrientation` (FLOAT, 0.0).
Note: list label is the generic "List" — not "Item List".

**"Door List"** (struct type 8):
`ObjectId` (DWORD, default 0x7f000000), `Bearing` (FLOAT, 0.0),
`X`/`Y`/`Z` (FLOAT, 0.0).
Note: uses short position names and `Bearing` angle, not XYZ orientation vector.
`LoadObjectState` called on save-game loads. Template loaded internally by `LoadDoorExternal`.

**"Placeable List"** (struct type 9):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`Bearing` (FLOAT, 0.0), `X`/`Y`/`Z` (FLOAT, 0.0).
Same position/orientation naming as doors.

**"WaypointList"** (struct type 5):
`ObjectId` (DWORD, default 0x7f000000),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0).
No orientation fields. Always loads inline (ignores `UseTemplates`). Z adjusted by `ComputeHeight`.

**"SoundList"** (struct type 6):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`GeneratedType` (DWORD → **byte truncation**, default 0),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0).
No orientation fields.

**"TriggerList"** (struct type 1):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`LinkedToModule` (CResRef), `TransitionDestination` (CExoLocString),
`LinkedTo` (CExoString), `LinkedToFlags` (BYTE, default 0),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0), `Geometry` (List).
Trigger geometry sub-list entries reuse UTT geometry format (X/Y/Z floats).

**"StoreList"** (struct type 0xb):
`ObjectId` (DWORD, default 0x7f000000), `ResRef` (CResRef — **not** "TemplateResRef"),
`XOrientation`/`YOrientation`/`ZOrientation` (FLOAT, 0.0),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0).
Orientation normalized; zero-length vector → fallback (0, 1, 0).

**"Encounter List"** (struct type 7):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0),
`Geometry` (List), `SpawnPointList` (List).
Geometry and SpawnPointList reuse UTE sub-schema format.

**"AreaEffectList"** (struct type 0xd):
`ObjectId` (DWORD, default 0x7f000000),
`OrientationX`/`OrientationY`/`OrientationZ` (FLOAT, 0.0),
`PositionX`/`PositionY`/`PositionZ` (FLOAT, 0.0).
Note: unique field naming ("OrientationX" not "XOrientation", "PositionX" not "XPosition").
Orientation normalized; zero-length vector → fallback (0, 1, 0).
No template reference — always loads inline via `LoadEffect`.

#### Structs (2 nested structs)

**"AreaProperties"** (struct):
Read by `LoadProperties` (`0x00507490`) + `CSWSAmbientSound::Load` (`0x005c95f0`).
Fields: `Unescapable` (BYTE), `StealthXPMax` (DWORD), `StealthXPCurrent` (DWORD — clamped to `StealthXPMax`), `StealthXPLoss` (DWORD), `StealthXPEnabled` (BYTE), `TransPending` (BYTE), `TransPendNextID` (BYTE), `TransPendCurrID` (BYTE), `SunFogColor` (DWORD), `MusicDelay` (INT), `MusicDay` (INT), `MusicNight` (INT), `MusicBattle` (INT), `AmbientSndDay` (INT), `AmbientSndNight` (INT), `AmbientSndDayVol` (INT → byte truncation), `AmbientSndNitVol` (INT → byte truncation).
Note: `RestrictMode` is read from the **ARE** file within this function, not from GIT.

**"AreaMap"** (struct):
Read by `LoadMaps` (`0x00505da0`). Save-game only data.
Fields: `AreaMapResX` (INT, 0), `AreaMapResY` (INT, 0), `AreaMapDataSize` (DWORD, 0), `AreaMapData` (VOID — binary blob, size = AreaMapDataSize × 4 bytes).

#### Camera List (1 list)

**"CameraList"**: Read by `LoadPlaceableCameras` (`0x00505eb0`). Client-side only.
Max 50 entries (≥ 51 → loader returns failure).
Per entry: `CameraID` (INT, default -1), `Position` (Vector, default (0,0,0)), `Orientation` (Quaternion, default (0,0,0,1)), `Pitch` (FLOAT, 0.0), `Height` (FLOAT, 0.0), `FieldOfView` (FLOAT, default **55.0**), `MicRange` (FLOAT, 0.0).
Note: `Position` and `Orientation` use GFF Vector/Quaternion composite types (ReadFieldVector/ReadFieldQuaternion), not individual float fields.

#### Behavioral Findings

- **Interior weather zeroing**: `LoadGIT` checks area interior flag; if set, `CurrentWeather` → 0xFF, `WeatherStarted` → 0.
- **UseTemplates branching**: When `UseTemplates` ≠ 0, loaders read `TemplateResRef` and call `LoadFromTemplate`; when 0, they call inline `LoadX` with the GFF struct directly. Waypoints always load inline regardless.
- **Field naming inconsistency**: Position fields use "XPosition"/"YPosition"/"ZPosition" in most lists, but "X"/"Y"/"Z" in Door List and Placeable List, and "PositionX"/"PositionY"/"PositionZ" in AreaEffectList. Orientation uses "XOrientation"/"YOrientation"/"ZOrientation" in most lists, "Bearing" (single float) for doors/placeables, and "OrientationX"/"OrientationY"/"OrientationZ" for area effects.
- **Store ResRef naming**: StoreList uses "ResRef" not "TemplateResRef" for the template reference.
- **Items generic list label**: Item list uses the bare label "List" instead of a type-prefixed name.
- **Sound GeneratedType truncation**: Read as DWORD but stored to byte — upper 24 bits discarded.
- **Orientation normalization**: Stores and area effects normalize the orientation vector; if zero-length, fall back to (0, 1, 0).
- **Camera limit**: Max 50 cameras; list with ≥ 51 entries causes loader to return 0 (failure).
- **StealthXPCurrent clamping**: Clamped to `StealthXPMax` on load.
- **AmbientSndDayVol/AmbientSndNitVol truncation**: Read as INT but stored to byte.

#### Linter Rules

1. `CurrentWeather`/`WeatherStarted` on interior areas → dead data, engine zeroes (info)
2. Field naming: position/orientation field names vary by list type — not a lint error but worth documenting
3. `StealthXPCurrent` > `StealthXPMax` → clamped (warn)
4. `AmbientSndDayVol`/`AmbientSndNitVol` > 255 → truncated (warn)
5. `GeneratedType` > 255 → truncated (warn)
6. CameraList with ≥ 51 entries → engine rejection (error)
7. AreaEffectList entries with no template ref always load inline — cannot use templates (info)

---

