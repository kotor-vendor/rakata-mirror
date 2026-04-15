# ARE — Area (2026-02-21)

**Functions**: `CSWSArea::LoadArea` (`0x0050e190`, dispatcher), `LoadAreaHeader` (`0x00508c50`, 5246 bytes), `LoadRoomInfo` (`0x005073d0`, LYT), `LoadPathPoints` (`0x00508400`, PTH), `SaveAreaEffects` (`0x00507d60`)

`LoadArea` dispatcher calls `LoadAreaHeader` (ARE GFF), `LoadRoomInfo` (LYT file), `LoadGIT` (GIT file), `LoadPathPoints` (PTH file). **Only `LoadAreaHeader` reads from the ARE GFF.**

#### Engine Fields (61 scalar + 4 scripts + 3 lists + 1 struct)

**Identity**: `ID` (INT, 0), `Creator_ID` (INT, 0), `Version` (DWORD, 0), `Comments` (CExoString, ""), `Name` (CExoLocString), `Tag` (CExoString, "" — **lowercased on load**).

**Scripts (4)**: `OnHeartbeat`, `OnUserDefined`, `OnEnter`, `OnExit` — all CResRef.

**Flags & Mode**: `Flags` (DWORD, 0 — bit 0 = interior), `CameraStyle` (INT, 0), `DefaultEnvMap` (CResRef), `Unescapable` (BYTE), `RestrictMode` (BYTE — **triggers UnstealthParty on non-zero change**).

**Weather**: `ChanceRain`/`ChanceSnow`/`ChanceLightning`/`WindPower` (INT → byte truncation, 0), `ChanceFog` (INT, 0 — **NOT truncated**, unique among weather fields).

**Lighting**: `MoonAmbientColor`/`MoonDiffuseColor`/`MoonFogColor`/`SunAmbientColor`/`SunDiffuseColor`/`SunFogColor`/`DynAmbientColor` (DWORD, 0), `MoonFogNear`/`MoonFogFar`/`SunFogNear`/`SunFogFar` (FLOAT, **default 10000.0**, clamped ≥0), `MoonFogOn`/`SunFogOn`/`MoonShadows`/`SunShadows` (BYTE, 0), `DayNightCycle`/`IsNight` (BYTE, 0), `ShadowOpacity` (BYTE), `LightingScheme` (BYTE, 0), `NoRest` (BYTE).

**Skill modifiers**: `ModSpotCheck`/`ModListenCheck` (INT, 0).

**Grass**: `Grass_Diffuse`/`Grass_Ambient` (DWORD, 0), `Grass_Density`/`Grass_QuadSize` (FLOAT, 0.0), `Grass_TexName` (CResRef, "" — **defaults to "grass" if empty**), `Grass_Prob_LL`/`Grass_Prob_LR`/`Grass_Prob_UL`/`Grass_Prob_UR` (FLOAT, 0.0), `AlphaTest` (FLOAT, **default 0.2** not 0.0).

**Stealth/Transition (save-state)**: `StealthXPMax` (DWORD, clamps current), `StealthXPCurrent` (DWORD, default=max), `StealthXPLoss` (DWORD), `StealthXPEnabled` (BYTE), `TransPending`/`TransPendNextID`/`TransPendCurrID` (BYTE).

**Other**: `LoadScreenID` (WORD, 0), `MiniGame` (GetStructFromStruct, see below).

**MiniGame struct** (read via `CSWMiniGame::Load` at 0x006723d0, 1380 bytes):

Root fields:
- `Type` (DWORD, default 0) - minigame type: 1 = swoop racing, 2 = turret
- `MovementPerSec` (FLOAT, default: 6.0 if Type==1, 90.0 if Type==2, 0.0 otherwise)
- `LateralAccel` (FLOAT, default 60.0)
- `Bump_Plane` (DWORD, default 0, clamped to 0..3)
- `DoBumping` (BYTE, default 0)
- `UseInertia` (BYTE, default 0)
- `DOF` (DWORD, default 0, masked to low 3 bits)
- `Music` (CResRef, default "")
- `Far_Clip` (FLOAT, default 100.0)
- `Near_Clip` (FLOAT, default 0.1)
- `CameraViewAngle` (FLOAT, default 65.0)

`Player` sub-struct (GetStructFromStruct):
- `Models` list - per entry: `Model` (CResRef), `RotatingModel` (BYTE, default 1)
- `Track` (CResRef)
- `Camera` (CResRef, Type==2 only)
- `CameraRotate` (BYTE, default 0, Type==2 only)
- `Mouse` sub-struct: `AxisX` (DWORD, 0), `AxisY` (DWORD, 0), `FlipAxisX` (BYTE, 0), `FlipAxisY` (BYTE, 0)
- `Enemies` list - per enemy: `Models` list (Model/RotatingModel), `Track` (CResRef)
- `Obstacles` list - per obstacle: `Name` (CResRef)

**Rooms list**: Per room: `RoomName` (CExoString), `EnvAudio` (INT, 0), `AmbientScale` (FLOAT, 0.0); nested `PartSounds`: `Looping` (BYTE, 0), `ModelPart` (CExoString), `OmenEvent` (CExoString), `Sound` (CResRef).

**Map struct** (conditional on minimap TGA/TPC existence): `MapResX` (INT, must be nonzero), `NorthAxis` (INT, 0), `MapZoom` (INT, **default 1**), `MapPt1X`/`1Y`/`2X`/`2Y` (dual-path: FLOAT or INT), `WorldPt1X`/`1Y`/`2X`/`2Y` (FLOAT, 0.0).

**Expansion_List**: Per entry: `Expansion_Name` (CExoLocString), `Expansion_ID` (INT, 0).

#### Behavioral Findings

- **Tag lowercased on load** via `CExoString::LowerCase` — unique among all audited types.
- **Interior weather zeroing**: If `Flags` bit 0 set, all weather values forced to 0.
- **Weather INT→byte truncation**: ChanceRain/Snow/Lightning/WindPower stored as byte. ChanceFog is the exception (stays INT).
- **Fog distance defaults 10000.0**, not 0.0; clamped ≥0.
- **AlphaTest default 0.2**, not 0.0.
- **Grass_TexName fallback**: Empty/invalid resref → "grass".
- **Map struct conditional**: Only read when minimap TGA/TPC resource exists.
- **MapPt dual-path**: Engine checks field type — reads as FLOAT if type==FLOAT, otherwise as INT.
- **MapZoom default 1**, not 0.
- **RestrictMode behavioral**: Non-zero change triggers `CSWPartyTable::UnstealthParty`.

#### Rust Model Assessment

**19 fields NOT read by K1 engine**: `DisableTransit`, `NoHangBack`, `PlayerOnly`, `PlayerVsPlayer` (NWN/K2 flags), `Grass_Emissive` (rendering), 12 `Dirty*` fields (toolset rendering), room `ForceRating` (K2), room `DisableWeather` (K2).

**7 engine-read fields missing from typed model**: `RestrictMode` (BYTE, behavioral), `ChanceFog` (INT), `MiniGame` (struct), `StealthXPCurrent`/`TransPending`/`TransPendNextID`/`TransPendCurrID` (save-state). All pass through via `source_root`.

**Default mismatches**: fog near/far 0.0 vs engine 10000.0; AlphaTest 0.0 vs engine 0.2; MapZoom 0 vs engine 1.

#### Linter Rules

1. `Flags` bit 0 → interior → weather zeroed (warn)
2. ChanceRain/Snow/Lightning/WindPower > 255 → truncated (warn)
3. Fog near/far < 0 → clamped to 0 (warn)
4. `Grass_TexName` empty → "grass" fallback (info)
5. 19 toolset/K2 fields never read by K1 (info)
6. `Tag` lowercased on load (warn)
7. `RestrictMode` non-zero change → unstealth (warn)
8. Map struct only read when minimap texture exists (info)

---

