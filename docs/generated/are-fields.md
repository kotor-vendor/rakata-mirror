<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `Rooms.ForceRating` | INT | never reads it \[1\] | not one constant \[2\] |
| `Rooms.DisableWeather` | BYTE | never reads it \[1\] | not one constant \[2\] |
| `DisableTransit` | BYTE | never reads it \[3\] | not one constant \[2\] |
| `NoHangBack` | BYTE | never reads it \[3\] | not one constant \[2\] |
| `PlayerVsPlayer` | BYTE | never reads it \[3\] | not one constant \[2\] |
| `Grass_Emissive` | DWORD | never reads it \[4\] | not one constant \[2\] |
| `DirtyARGBOne` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtySizeOne` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtyFormulaOne` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtyFuncOne` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtyARGBTwo` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtySizeTwo` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtyFormulaTwo` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtyFuncTwo` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtyARGBThree` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtySizeThree` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtyFormulaThre` | INT | never reads it \[4\] | not one constant \[2\] |
| `DirtyFuncThree` | INT | never reads it \[4\] | not one constant \[2\] |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `ID` | INT | stamps `0` \[5\] |
| `Creator_ID` | INT | stamps `0` \[5\] |
| `Version` | DWORD | stamps `0` \[5\] |
| `Comments` | CExoString | stamps `""` \[5\] |
| `Name` | CExoLocString | stamps `empty` \[5\] |
| `Tag` | CExoString | stamps `""` \[6\] |
| `OnHeartbeat` | CResRef | **NOT EXAMINED** |
| `OnUserDefined` | CResRef | **NOT EXAMINED** |
| `OnEnter` | CResRef | **NOT EXAMINED** |
| `OnExit` | CResRef | **NOT EXAMINED** |
| `Flags` | DWORD | stamps `0` \[5\] |
| `CameraStyle` | INT | stamps `0` \[5\] |
| `DefaultEnvMap` | CResRef | stamps `""` \[5\] |
| `Unescapable` | BYTE | keeps `0` \[7\] |
| `RestrictMode` | BYTE | keeps `0` \[8\] |
| `ChanceRain` | INT | stamps `0` \[5\] |
| `ChanceSnow` | INT | stamps `0` \[5\] |
| `ChanceLightning` | INT | stamps `0` \[5\] |
| `WindPower` | INT | stamps `0` \[5\] |
| `ChanceFog` | INT | stamps `0` \[5\] |
| `MoonAmbientColor` | DWORD | stamps `0` \[5\] |
| `MoonDiffuseColor` | DWORD | stamps `0` \[5\] |
| `MoonFogColor` | DWORD | stamps `0` \[5\] |
| `SunAmbientColor` | DWORD | stamps `0` \[5\] |
| `SunDiffuseColor` | DWORD | stamps `0` \[5\] |
| `SunFogColor` | DWORD | stamps `0` \[5\] |
| `DynAmbientColor` | DWORD | stamps `0` \[5\] |
| `MoonFogNear` | FLOAT | stamps `10000.0` \[9\] |
| `MoonFogFar` | FLOAT | stamps `10000.0` \[9\] |
| `SunFogNear` | FLOAT | stamps `10000.0` \[9\] |
| `SunFogFar` | FLOAT | stamps `10000.0` \[9\] |
| `MoonFogOn` | BYTE | stamps `0` \[5\] |
| `SunFogOn` | BYTE | stamps `0` \[5\] |
| `MoonShadows` | BYTE | stamps `0` \[5\] |
| `SunShadows` | BYTE | stamps `0` \[5\] |
| `DayNightCycle` | BYTE | stamps `0` \[10\] |
| `IsNight` | BYTE | stamps `0` \[5\] |
| `ShadowOpacity` | BYTE | stamps `0` \[5\] |
| `LightingScheme` | BYTE | stamps `0` \[5\] |
| `NoRest` | BYTE | keeps `0` \[7\] |
| `ModSpotCheck` | INT | stamps `0` \[5\] |
| `ModListenCheck` | INT | stamps `0` \[5\] |
| `Grass_Diffuse` | DWORD | stamps `0` \[5\] |
| `Grass_Ambient` | DWORD | stamps `0` \[5\] |
| `Grass_Density` | FLOAT | stamps `0.0` \[5\] |
| `Grass_QuadSize` | FLOAT | stamps `0.0` \[5\] |
| `Grass_TexName` | CResRef | **NOT EXAMINED** |
| `Grass_Prob_LL` | FLOAT | stamps `0.0` \[5\] |
| `Grass_Prob_LR` | FLOAT | stamps `0.0` \[5\] |
| `Grass_Prob_UL` | FLOAT | stamps `0.0` \[5\] |
| `Grass_Prob_UR` | FLOAT | stamps `0.0` \[5\] |
| `AlphaTest` | FLOAT | stamps `0.2` \[11\] |
| `StealthXPMax` | DWORD | **NOT EXAMINED** |
| `StealthXPCurrent` | DWORD | not one constant \[12\] |
| `StealthXPLoss` | DWORD | keeps `0` \[7\] |
| `StealthXPEnabled` | BYTE | keeps `0` \[7\] |
| `TransPending` | BYTE | keeps `0` \[7\] |
| `TransPendNextID` | BYTE | keeps `0` \[7\] |
| `TransPendCurrID` | BYTE | keeps `0` \[7\] |
| `LoadScreenID` | WORD | stamps `0` \[5\] |
| `Rooms` | List | **NOT EXAMINED** |
| `Rooms.PartSounds` | List | not one constant \[13\] |
| `Rooms.RoomName` | CExoString | stamps `""` \[5\] |
| `Rooms.EnvAudio` | INT | stamps `0` \[5\] |
| `Rooms.AmbientScale` | FLOAT | stamps `0.0` \[5\] |
| `Expansion_List` | List | **NOT EXAMINED** |
| `Expansion_List.Expansion_Name` | CExoLocString | stamps `empty` \[5\] |
| `Expansion_List.Expansion_ID` | INT | stamps `0` \[5\] |
| `Map` | Struct | **NOT EXAMINED** |
| `Map.MapResX` | INT | stamps `0` \[14\] |
| `Map.NorthAxis` | INT | stamps `0` \[5\] |
| `Map.MapZoom` | INT | stamps `1` \[15\] |
| `Map.MapPt1X` | FLOAT | stamps `0.0` \[16\] |
| `Map.MapPt1Y` | FLOAT | stamps `0.0` \[16\] |
| `Map.MapPt2X` | FLOAT | stamps `0.0` \[16\] |
| `Map.MapPt2Y` | FLOAT | stamps `0.0` \[16\] |
| `Map.WorldPt1X` | FLOAT | stamps `0.0` \[16\] |
| `Map.WorldPt1Y` | FLOAT | stamps `0.0` \[16\] |
| `Map.WorldPt2X` | FLOAT | stamps `0.0` \[16\] |
| `Map.WorldPt2Y` | FLOAT | stamps `0.0` \[16\] |
| `MiniGame` | Struct | not one constant \[17\] |
| `MiniGame.Type` | DWORD | **NOT EXAMINED** |
| `MiniGame.MovementPerSec` | FLOAT | **NOT EXAMINED** |
| `MiniGame.LateralAccel` | FLOAT | **NOT EXAMINED**; we substitute `60.0` |
| `MiniGame.Bump_Plane` | DWORD | **NOT EXAMINED** |
| `MiniGame.DoBumping` | BYTE | **NOT EXAMINED** |
| `MiniGame.UseInertia` | BYTE | **NOT EXAMINED** |
| `MiniGame.DOF` | DWORD | **NOT EXAMINED** |
| `MiniGame.Music` | CResRef | **NOT EXAMINED** |
| `MiniGame.Far_Clip` | FLOAT | **NOT EXAMINED**; we substitute `100.0` |
| `MiniGame.Near_Clip` | FLOAT | **NOT EXAMINED**; we substitute `0.1` |
| `MiniGame.CameraViewAngle` | FLOAT | **NOT EXAMINED**; we substitute `65.0` |
| `MiniGame.Player` | Struct | **NOT EXAMINED** |
| `MiniGame.Player.Models` | List | **NOT EXAMINED** |
| `MiniGame.Player.Models.Model` | CResRef | **NOT EXAMINED** |
| `MiniGame.Player.Models.RotatingModel` | BYTE | **NOT EXAMINED**; we substitute `1` |
| `MiniGame.Player.Track` | CResRef | **NOT EXAMINED** |
| `MiniGame.Player.Hit_Points` | DWORD | the page does not say \[18\] |
| `MiniGame.Player.Max_HPs` | DWORD | the page does not say \[18\] |
| `MiniGame.Player.Sphere_Radius` | FLOAT | the page does not say; we substitute `-1.0` \[18\] |
| `MiniGame.Player.Invince_Period` | FLOAT | stamps `0.0` \[19\] |
| `MiniGame.Player.Bump_Damage` | INT | stamps `0` \[20\] |
| `MiniGame.Player.Num_Loops` | INT | the page does not say; we substitute `-10` \[21\] |
| `MiniGame.Player.Scripts` | Struct | **NOT EXAMINED** |
| `MiniGame.Player.Scripts.OnCreate` | CResRef | stamps `""` \[22\] |
| `MiniGame.Player.Scripts.OnHeartbeat` | CResRef | stamps `""` \[22\] |
| `MiniGame.Player.Scripts.OnAnimEvent` | CResRef | stamps `""` \[22\] |
| `MiniGame.Player.Scripts.OnHitBullet` | CResRef | stamps `""` \[22\] |
| `MiniGame.Player.Scripts.OnHitFollower` | CResRef | stamps `""` \[22\] |
| `MiniGame.Player.Scripts.OnDamage` | CResRef | stamps `""` \[22\] |
| `MiniGame.Player.Scripts.OnDeath` | CResRef | stamps `""` \[22\] |
| `MiniGame.Player.Scripts.OnFire` | CResRef | stamps `""` \[22\] |
| `MiniGame.Player.Scripts.OnHitObstacle` | CResRef | stamps `""` \[22\] |
| `MiniGame.Player.Scripts.OnTrackLoop` | CResRef | stamps `""` \[22\] |
| `MiniGame.Player.Sounds` | Struct | **NOT EXAMINED** |
| `MiniGame.Player.Sounds.Engine` | CResRef | stamps `""` \[23\] |
| `MiniGame.Player.Sounds.Death` | CResRef | stamps `""` \[23\] |
| `MiniGame.Player.Gun_Banks` | List | **NOT EXAMINED** |
| `MiniGame.Player.Gun_Banks.BankID` **(required)** | DWORD | stamps `4294967295` \[24\] |
| `MiniGame.Player.Gun_Banks.Gun_Model` **(required)** | CResRef | not one constant \[25\] |
| `MiniGame.Player.Gun_Banks.Bullet` | Struct | **NOT EXAMINED** |
| `MiniGame.Player.Gun_Banks.Bullet.Damage` **(required)** | DWORD | not one constant \[26\] |
| `MiniGame.Player.Gun_Banks.Bullet.Lifespan` **(required)** | FLOAT | not one constant \[26\] |
| `MiniGame.Player.Gun_Banks.Bullet.Rate_Of_Fire` **(required)** | FLOAT | not one constant \[26\] |
| `MiniGame.Player.Gun_Banks.Bullet.Speed` **(required)** | FLOAT | not one constant \[26\] |
| `MiniGame.Player.Gun_Banks.Bullet.Target_Type` **(required)** | DWORD | not one constant \[26\] |
| `MiniGame.Player.Gun_Banks.Bullet.Bullet_Model` | CResRef | stamps `""` \[27\] |
| `MiniGame.Player.Gun_Banks.Bullet.Collision_Sound` | CResRef | stamps `""` \[27\] |
| `MiniGame.Player.Gun_Banks.Fire_Sound` | CResRef | stamps `""` \[28\] |
| `MiniGame.Player.Gun_Banks.Sensing_Radius` | FLOAT | not one constant \[26\] |
| `MiniGame.Player.Gun_Banks.Horiz_Spread` | FLOAT | not one constant \[26\] |
| `MiniGame.Player.Gun_Banks.Vert_Spread` | FLOAT | not one constant \[26\] |
| `MiniGame.Player.Gun_Banks.Inaccuracy` | FLOAT | not one constant \[26\] |
| `MiniGame.Player.Camera` | CResRef | **NOT EXAMINED** |
| `MiniGame.Player.CameraRotate` | BYTE | **NOT EXAMINED** |
| `MiniGame.Player.Minimum_Speed` | FLOAT | the page does not say; we substitute `-1.0` \[29\] |
| `MiniGame.Player.Maximum_Speed` | FLOAT | stamps `100.0` \[30\] |
| `MiniGame.Player.Accel_Secs` | FLOAT | not one constant; we substitute `-1.0` \[31\] |
| `MiniGame.Player.TunnelXPos` | FLOAT | stamps `0.0` \[32\] |
| `MiniGame.Player.TunnelXNeg` | FLOAT | stamps `0.0` \[32\] |
| `MiniGame.Player.TunnelYPos` | FLOAT | **NOT EXAMINED** |
| `MiniGame.Player.TunnelYNeg` | FLOAT | **NOT EXAMINED** |
| `MiniGame.Player.TunnelZPos` | FLOAT | stamps `0.0` \[32\] |
| `MiniGame.Player.TunnelZNeg` | FLOAT | stamps `0.0` \[32\] |
| `MiniGame.Player.TunnelInfinite` | Vector3 | **NOT EXAMINED** |
| `MiniGame.Player.Start_Offset_X` | FLOAT | stamps `0.0` \[33\] |
| `MiniGame.Player.Start_Offset_Y` | FLOAT | stamps `0.0` \[33\] |
| `MiniGame.Player.Start_Offset_Z` | FLOAT | stamps `0.0` \[33\] |
| `MiniGame.Player.Target_Offset_X` | FLOAT | stamps `0.0` \[34\] |
| `MiniGame.Player.Target_Offset_Y` | FLOAT | stamps `0.0` \[34\] |
| `MiniGame.Player.Target_Offset_Z` | FLOAT | stamps `0.0` \[34\] |
| `MiniGame.Mouse` | Struct | not one constant \[17\] |
| `MiniGame.Mouse.AxisX` | DWORD | **NOT EXAMINED** |
| `MiniGame.Mouse.AxisY` | DWORD | **NOT EXAMINED** |
| `MiniGame.Mouse.FlipAxisX` | BYTE | **NOT EXAMINED** |
| `MiniGame.Mouse.FlipAxisY` | BYTE | **NOT EXAMINED** |
| `MiniGame.Enemies` | List | **NOT EXAMINED** |
| `MiniGame.Enemies.Models` | List | **NOT EXAMINED** |
| `MiniGame.Enemies.Models.Model` | CResRef | **NOT EXAMINED** |
| `MiniGame.Enemies.Models.RotatingModel` | BYTE | **NOT EXAMINED**; we substitute `1` |
| `MiniGame.Enemies.Track` | CResRef | **NOT EXAMINED** |
| `MiniGame.Enemies.Hit_Points` | DWORD | the page does not say \[18\] |
| `MiniGame.Enemies.Max_HPs` | DWORD | the page does not say \[18\] |
| `MiniGame.Enemies.Sphere_Radius` | FLOAT | the page does not say; we substitute `-1.0` \[18\] |
| `MiniGame.Enemies.Invince_Period` | FLOAT | stamps `0.0` \[19\] |
| `MiniGame.Enemies.Bump_Damage` | INT | stamps `0` \[20\] |
| `MiniGame.Enemies.Num_Loops` | INT | the page does not say; we substitute `-10` \[21\] |
| `MiniGame.Enemies.Scripts` | Struct | **NOT EXAMINED** |
| `MiniGame.Enemies.Scripts.OnCreate` | CResRef | stamps `""` \[22\] |
| `MiniGame.Enemies.Scripts.OnHeartbeat` | CResRef | stamps `""` \[22\] |
| `MiniGame.Enemies.Scripts.OnAnimEvent` | CResRef | stamps `""` \[22\] |
| `MiniGame.Enemies.Scripts.OnHitBullet` | CResRef | stamps `""` \[22\] |
| `MiniGame.Enemies.Scripts.OnHitFollower` | CResRef | stamps `""` \[22\] |
| `MiniGame.Enemies.Scripts.OnDamage` | CResRef | stamps `""` \[22\] |
| `MiniGame.Enemies.Scripts.OnDeath` | CResRef | stamps `""` \[22\] |
| `MiniGame.Enemies.Scripts.OnFire` | CResRef | stamps `""` \[22\] |
| `MiniGame.Enemies.Scripts.OnHitObstacle` | CResRef | stamps `""` \[22\] |
| `MiniGame.Enemies.Scripts.OnTrackLoop` | CResRef | stamps `""` \[22\] |
| `MiniGame.Enemies.Sounds` | Struct | **NOT EXAMINED** |
| `MiniGame.Enemies.Sounds.Engine` | CResRef | stamps `""` \[23\] |
| `MiniGame.Enemies.Sounds.Death` | CResRef | stamps `""` \[23\] |
| `MiniGame.Enemies.Gun_Banks` | List | **NOT EXAMINED** |
| `MiniGame.Enemies.Gun_Banks.BankID` **(required)** | DWORD | stamps `4294967295` \[24\] |
| `MiniGame.Enemies.Gun_Banks.Gun_Model` **(required)** | CResRef | not one constant \[25\] |
| `MiniGame.Enemies.Gun_Banks.Bullet` | Struct | **NOT EXAMINED** |
| `MiniGame.Enemies.Gun_Banks.Bullet.Damage` **(required)** | DWORD | not one constant \[26\] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Lifespan` **(required)** | FLOAT | not one constant \[26\] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Rate_Of_Fire` **(required)** | FLOAT | not one constant \[26\] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Speed` **(required)** | FLOAT | not one constant \[26\] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Target_Type` **(required)** | DWORD | not one constant \[26\] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Bullet_Model` | CResRef | stamps `""` \[27\] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Collision_Sound` | CResRef | stamps `""` \[27\] |
| `MiniGame.Enemies.Gun_Banks.Fire_Sound` | CResRef | stamps `""` \[28\] |
| `MiniGame.Enemies.Gun_Banks.Sensing_Radius` | FLOAT | not one constant \[26\] |
| `MiniGame.Enemies.Gun_Banks.Horiz_Spread` | FLOAT | not one constant \[26\] |
| `MiniGame.Enemies.Gun_Banks.Vert_Spread` | FLOAT | not one constant \[26\] |
| `MiniGame.Enemies.Gun_Banks.Inaccuracy` | FLOAT | not one constant \[26\] |
| `MiniGame.Enemies.Trigger` | BYTE | stamps `0` \[35\] |
| `MiniGame.Obstacles` | List | **NOT EXAMINED** |
| `MiniGame.Obstacles.Name` | CResRef | **NOT EXAMINED** |
| `MiniGame.Obstacles.Scripts` | Struct | **NOT EXAMINED** |
| `MiniGame.Obstacles.Scripts.OnCreate` | CResRef | stamps `""` \[22\] |
| `MiniGame.Obstacles.Scripts.OnHeartbeat` | CResRef | stamps `""` \[22\] |
| `MiniGame.Obstacles.Scripts.OnAnimEvent` | CResRef | stamps `""` \[22\] |
| `MiniGame.Obstacles.Scripts.OnHitBullet` | CResRef | stamps `""` \[22\] |
| `MiniGame.Obstacles.Scripts.OnHitFollower` | CResRef | stamps `""` \[22\] |
| `PlayerOnly` | BYTE | **NOT EXAMINED** |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. [are.md](are.md): neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build
2. [are.md](are.md): nothing reads this, so there is no absent-value for a reader to hold
3. [are.md](are.md): ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads
4. [are.md](are.md): Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist
5. [are.md](are.md): an unconditional literal default at the read site, no presence check
6. [are.md](are.md): an empty-string default, then lowercased through SetTag either way
7. [are.md](are.md): one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction
8. [are.md](are.md): RestrictMode follows the carry-over mechanism and the constructor zero-initializes it before LoadAreaHeader's single pass runs
9. [are.md](are.md): fog ranges default to an immense 10000.0, clamped to >= 0.0
10. [are.md](are.md): the constructor sets 1 but the read stamps a hardcoded literal 0, so an area missing this loads with the cycle off; the constructor default is never reachable through this load path
11. [are.md](are.md): AlphaTest defaults to 0.2, not the 0.0 older tools assume
12. [are.md](are.md): StealthXPCurrent's own read chains off StealthXPMax rather than its own prior value, so no literal describes the absent case
13. [are.md](are.md): the PartSounds loop processes every index regardless, and each entry field is an unconditional default with no per-entry presence gate
14. [are.md](are.md): MapResX reads an unconditional literal 0, and that same 0 is then tested as a gating sentinel; if it holds, NorthAxis/MapPt*/WorldPt* are never read at all
15. [are.md](are.md): MapZoom evaluates to a default scaling scalar of 1, not 0
16. [are.md](are.md): resolves to 0 either way the type check goes; only reached when MapResX is nonzero
17. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): the MiniGame struct configures an optional subsystem gated on its own Type field, so an omitted struct builds no minigame rather than resolving a value
18. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md#the-shared-vehicle-base-cswtrackfollower): the read's default fails its own apply gate, so the object's already-constructed value is left untouched; the page does not name that constructed value
19. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): Invince_Period defaults to 0.0 and is applied whenever the read value is >= 0.0, which is trivially true
20. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): Bump_Damage defaults to 0, written unconditionally with no gate
21. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md#the-shared-vehicle-base-cswtrackfollower): Num_Loops passes a default sentinel of -10 unconditionally into a virtual setter whose own absence handling was not traced further
22. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value
23. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): LoadSounds reads Engine and Death, both defaulting to empty CResRef and always written
24. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): BankID is read with a default of 0xffffffff if absent, and the build gate checks the resolved value against that same literal
25. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): Gun_Model defaults empty and is gated by resref validity; invalid or absent aborts the whole bank
26. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created
27. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): default empty, read unconditionally once Target_Type has succeeded
28. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): Fire_Sound defaults empty and is read unconditionally after the Bullet struct completes
29. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md#movement-and-track-geometry-player-only): the movement table gives Minimum_Speed a default sentinel of -1.0 applied only if >= 0.0, so the gate fails and the constructed value stands; the page does not name it
30. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): Maximum_Speed defaults to 100.0, applied only if >= 0.0, which is effectively always
31. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): the raw Accel_Secs field is never stored; only the acceleration derived from it and the speed pair is kept
32. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): the tunnel bounds default to 0.0 each, written unconditionally with no carry-over gate
33. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): the start offsets default to 0.0 each, fed to SetOrigin unconditionally
34. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): the target offsets default to 0.0 each, unconditional
35. [minigame_deep_dive.md](../../internals/minigame_deep_dive.md): Trigger defaults to 0 when absent and that default is applied unconditionally, the read's presence flag never inspected
