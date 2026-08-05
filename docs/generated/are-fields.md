<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `ID` | INT | reads it | stamps `0` | [1] |
| `Creator_ID` | INT | reads it | stamps `0` | [1] |
| `Version` | DWORD | reads it | stamps `0` | [1] |
| `Comments` | CExoString | reads it | stamps `""` | [1] |
| `Name` | CExoLocString | reads it | stamps `empty` | [1] |
| `Tag` | CExoString | reads it | stamps `""` | [2] |
| `OnHeartbeat` | CResRef | reads it | **NOT EXAMINED** |  |
| `OnUserDefined` | CResRef | reads it | **NOT EXAMINED** |  |
| `OnEnter` | CResRef | reads it | **NOT EXAMINED** |  |
| `OnExit` | CResRef | reads it | **NOT EXAMINED** |  |
| `Flags` | DWORD | reads it | stamps `0` | [1] |
| `CameraStyle` | INT | reads it | stamps `0` | [1] |
| `DefaultEnvMap` | CResRef | reads it | stamps `""` | [1] |
| `Unescapable` | BYTE | reads it | keeps `0` | [3] |
| `RestrictMode` | BYTE | reads it | keeps `0` | [4] |
| `ChanceRain` | INT | reads it | stamps `0` | [1] |
| `ChanceSnow` | INT | reads it | stamps `0` | [1] |
| `ChanceLightning` | INT | reads it | stamps `0` | [1] |
| `WindPower` | INT | reads it | stamps `0` | [1] |
| `ChanceFog` | INT | reads it | stamps `0` | [1] |
| `MoonAmbientColor` | DWORD | reads it | stamps `0` | [1] |
| `MoonDiffuseColor` | DWORD | reads it | stamps `0` | [1] |
| `MoonFogColor` | DWORD | reads it | stamps `0` | [1] |
| `SunAmbientColor` | DWORD | reads it | stamps `0` | [1] |
| `SunDiffuseColor` | DWORD | reads it | stamps `0` | [1] |
| `SunFogColor` | DWORD | reads it | stamps `0` | [1] |
| `DynAmbientColor` | DWORD | reads it | stamps `0` | [1] |
| `MoonFogNear` | FLOAT | reads it | stamps `10000.0` | [5] |
| `MoonFogFar` | FLOAT | reads it | stamps `10000.0` | [5] |
| `SunFogNear` | FLOAT | reads it | stamps `10000.0` | [5] |
| `SunFogFar` | FLOAT | reads it | stamps `10000.0` | [5] |
| `MoonFogOn` | BYTE | reads it | stamps `0` | [1] |
| `SunFogOn` | BYTE | reads it | stamps `0` | [1] |
| `MoonShadows` | BYTE | reads it | stamps `0` | [1] |
| `SunShadows` | BYTE | reads it | stamps `0` | [1] |
| `DayNightCycle` | BYTE | reads it | stamps `0` | [6] |
| `IsNight` | BYTE | reads it | stamps `0` | [1] |
| `ShadowOpacity` | BYTE | reads it | stamps `0` | [1] |
| `LightingScheme` | BYTE | reads it | stamps `0` | [1] |
| `NoRest` | BYTE | reads it | keeps `0` | [3] |
| `ModSpotCheck` | INT | reads it | stamps `0` | [1] |
| `ModListenCheck` | INT | reads it | stamps `0` | [1] |
| `Grass_Diffuse` | DWORD | reads it | stamps `0` | [1] |
| `Grass_Ambient` | DWORD | reads it | stamps `0` | [1] |
| `Grass_Density` | FLOAT | reads it | stamps `0.0` | [1] |
| `Grass_QuadSize` | FLOAT | reads it | stamps `0.0` | [1] |
| `Grass_TexName` | CResRef | reads it | **NOT EXAMINED** |  |
| `Grass_Prob_LL` | FLOAT | reads it | stamps `0.0` | [1] |
| `Grass_Prob_LR` | FLOAT | reads it | stamps `0.0` | [1] |
| `Grass_Prob_UL` | FLOAT | reads it | stamps `0.0` | [1] |
| `Grass_Prob_UR` | FLOAT | reads it | stamps `0.0` | [1] |
| `AlphaTest` | FLOAT | reads it | stamps `0.2` | [7] |
| `StealthXPMax` | DWORD | reads it | **NOT EXAMINED** |  |
| `StealthXPCurrent` | DWORD | reads it | not one constant | [8] |
| `StealthXPLoss` | DWORD | reads it | keeps `0` | [3] |
| `StealthXPEnabled` | BYTE | reads it | keeps `0` | [3] |
| `TransPending` | BYTE | reads it | keeps `0` | [3] |
| `TransPendNextID` | BYTE | reads it | keeps `0` | [3] |
| `TransPendCurrID` | BYTE | reads it | keeps `0` | [3] |
| `LoadScreenID` | WORD | reads it | stamps `0` | [1] |
| `Rooms` | List | reads it | **NOT EXAMINED** |  |
| `Rooms.PartSounds` | List | reads it | not one constant | [9] |
| `Rooms.RoomName` | CExoString | reads it | stamps `""` | [1] |
| `Rooms.EnvAudio` | INT | reads it | stamps `0` | [1] |
| `Rooms.AmbientScale` | FLOAT | reads it | stamps `0.0` | [1] |
| `Rooms.ForceRating` | INT | never reads it: are.md: neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build | not one constant | [10] |
| `Rooms.DisableWeather` | BYTE | never reads it: are.md: neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build | not one constant | [10] |
| `Expansion_List` | List | reads it | **NOT EXAMINED** |  |
| `Expansion_List.Expansion_Name` | CExoLocString | reads it | stamps `empty` | [1] |
| `Expansion_List.Expansion_ID` | INT | reads it | stamps `0` | [1] |
| `Map` | Struct | reads it | **NOT EXAMINED** |  |
| `Map.MapResX` | INT | reads it | stamps `0` | [11] |
| `Map.NorthAxis` | INT | reads it | stamps `0` | [1] |
| `Map.MapZoom` | INT | reads it | stamps `1` | [12] |
| `Map.MapPt1X` | FLOAT | reads it | stamps `0.0` | [13] |
| `Map.MapPt1Y` | FLOAT | reads it | stamps `0.0` | [13] |
| `Map.MapPt2X` | FLOAT | reads it | stamps `0.0` | [13] |
| `Map.MapPt2Y` | FLOAT | reads it | stamps `0.0` | [13] |
| `Map.WorldPt1X` | FLOAT | reads it | stamps `0.0` | [13] |
| `Map.WorldPt1Y` | FLOAT | reads it | stamps `0.0` | [13] |
| `Map.WorldPt2X` | FLOAT | reads it | stamps `0.0` | [13] |
| `Map.WorldPt2Y` | FLOAT | reads it | stamps `0.0` | [13] |
| `MiniGame` | Struct | reads it | not one constant | [14] |
| `MiniGame.Type` | DWORD | reads it | **NOT EXAMINED** |  |
| `MiniGame.MovementPerSec` | FLOAT | reads it | **NOT EXAMINED** |  |
| `MiniGame.LateralAccel` | FLOAT | reads it | **NOT EXAMINED** |  |
| `MiniGame.Bump_Plane` | DWORD | reads it | **NOT EXAMINED** |  |
| `MiniGame.DoBumping` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.UseInertia` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.DOF` | DWORD | reads it | **NOT EXAMINED** |  |
| `MiniGame.Music` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Far_Clip` | FLOAT | reads it | **NOT EXAMINED** |  |
| `MiniGame.Near_Clip` | FLOAT | reads it | **NOT EXAMINED** |  |
| `MiniGame.CameraViewAngle` | FLOAT | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Models` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Models.Model` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Models.RotatingModel` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Track` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Hit_Points` | DWORD | reads it | the page does not say | [15] |
| `MiniGame.Player.Max_HPs` | DWORD | reads it | the page does not say | [15] |
| `MiniGame.Player.Sphere_Radius` | FLOAT | reads it | the page does not say | [15] |
| `MiniGame.Player.Invince_Period` | FLOAT | reads it | stamps `0.0` | [16] |
| `MiniGame.Player.Bump_Damage` | INT | reads it | stamps `0` | [17] |
| `MiniGame.Player.Num_Loops` | INT | reads it | the page does not say | [18] |
| `MiniGame.Player.Scripts` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Scripts.OnCreate` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnHeartbeat` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnAnimEvent` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnHitBullet` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnHitFollower` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnDamage` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnDeath` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnFire` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnHitObstacle` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnTrackLoop` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Player.Sounds` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Sounds.Engine` | CResRef | reads it | stamps `""` | [20] |
| `MiniGame.Player.Sounds.Death` | CResRef | reads it | stamps `""` | [20] |
| `MiniGame.Player.Gun_Banks` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Gun_Banks.BankID` | DWORD | reads it. **Required** | stamps `4294967295` | [21] |
| `MiniGame.Player.Gun_Banks.Gun_Model` | CResRef | reads it. **Required** | not one constant | [22] |
| `MiniGame.Player.Gun_Banks.Bullet` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Gun_Banks.Bullet.Damage` | DWORD | reads it. **Required** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Bullet.Lifespan` | FLOAT | reads it. **Required** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Bullet.Rate_Of_Fire` | FLOAT | reads it. **Required** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Bullet.Speed` | FLOAT | reads it. **Required** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Bullet.Target_Type` | DWORD | reads it. **Required** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Bullet.Bullet_Model` | CResRef | reads it | stamps `""` | [24] |
| `MiniGame.Player.Gun_Banks.Bullet.Collision_Sound` | CResRef | reads it | stamps `""` | [24] |
| `MiniGame.Player.Gun_Banks.Fire_Sound` | CResRef | reads it | stamps `""` | [25] |
| `MiniGame.Player.Gun_Banks.Sensing_Radius` | FLOAT | reads it | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Horiz_Spread` | FLOAT | reads it | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Vert_Spread` | FLOAT | reads it | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Inaccuracy` | FLOAT | reads it | not one constant | [23] |
| `MiniGame.Player.Camera` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.CameraRotate` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Minimum_Speed` | FLOAT | reads it | the page does not say | [26] |
| `MiniGame.Player.Maximum_Speed` | FLOAT | reads it | stamps `100.0` | [27] |
| `MiniGame.Player.Accel_Secs` | FLOAT | reads it | not one constant | [28] |
| `MiniGame.Player.TunnelXPos` | FLOAT | reads it | stamps `0.0` | [29] |
| `MiniGame.Player.TunnelXNeg` | FLOAT | reads it | stamps `0.0` | [29] |
| `MiniGame.Player.TunnelYPos` | FLOAT | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.TunnelYNeg` | FLOAT | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.TunnelZPos` | FLOAT | reads it | stamps `0.0` | [29] |
| `MiniGame.Player.TunnelZNeg` | FLOAT | reads it | stamps `0.0` | [29] |
| `MiniGame.Player.TunnelInfinite` | Vector | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Start_Offset_X` | FLOAT | reads it | stamps `0.0` | [30] |
| `MiniGame.Player.Start_Offset_Y` | FLOAT | reads it | stamps `0.0` | [30] |
| `MiniGame.Player.Start_Offset_Z` | FLOAT | reads it | stamps `0.0` | [30] |
| `MiniGame.Player.Target_Offset_X` | FLOAT | reads it | stamps `0.0` | [31] |
| `MiniGame.Player.Target_Offset_Y` | FLOAT | reads it | stamps `0.0` | [31] |
| `MiniGame.Player.Target_Offset_Z` | FLOAT | reads it | stamps `0.0` | [31] |
| `MiniGame.Mouse` | Struct | reads it | not one constant | [14] |
| `MiniGame.Mouse.AxisX` | DWORD | reads it | **NOT EXAMINED** |  |
| `MiniGame.Mouse.AxisY` | DWORD | reads it | **NOT EXAMINED** |  |
| `MiniGame.Mouse.FlipAxisX` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.Mouse.FlipAxisY` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Models` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Models.Model` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Models.RotatingModel` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Track` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Hit_Points` | DWORD | reads it | the page does not say | [15] |
| `MiniGame.Enemies.Max_HPs` | DWORD | reads it | the page does not say | [15] |
| `MiniGame.Enemies.Sphere_Radius` | FLOAT | reads it | the page does not say | [15] |
| `MiniGame.Enemies.Invince_Period` | FLOAT | reads it | stamps `0.0` | [16] |
| `MiniGame.Enemies.Bump_Damage` | INT | reads it | stamps `0` | [17] |
| `MiniGame.Enemies.Num_Loops` | INT | reads it | the page does not say | [18] |
| `MiniGame.Enemies.Scripts` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Scripts.OnCreate` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnHeartbeat` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnAnimEvent` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnHitBullet` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnHitFollower` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnDamage` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnDeath` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnFire` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnHitObstacle` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnTrackLoop` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Enemies.Sounds` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Sounds.Engine` | CResRef | reads it | stamps `""` | [20] |
| `MiniGame.Enemies.Sounds.Death` | CResRef | reads it | stamps `""` | [20] |
| `MiniGame.Enemies.Gun_Banks` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Gun_Banks.BankID` | DWORD | reads it. **Required** | stamps `4294967295` | [21] |
| `MiniGame.Enemies.Gun_Banks.Gun_Model` | CResRef | reads it. **Required** | not one constant | [22] |
| `MiniGame.Enemies.Gun_Banks.Bullet` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Gun_Banks.Bullet.Damage` | DWORD | reads it. **Required** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Lifespan` | FLOAT | reads it. **Required** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Rate_Of_Fire` | FLOAT | reads it. **Required** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Speed` | FLOAT | reads it. **Required** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Target_Type` | DWORD | reads it. **Required** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Bullet_Model` | CResRef | reads it | stamps `""` | [24] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Collision_Sound` | CResRef | reads it | stamps `""` | [24] |
| `MiniGame.Enemies.Gun_Banks.Fire_Sound` | CResRef | reads it | stamps `""` | [25] |
| `MiniGame.Enemies.Gun_Banks.Sensing_Radius` | FLOAT | reads it | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Horiz_Spread` | FLOAT | reads it | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Vert_Spread` | FLOAT | reads it | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Inaccuracy` | FLOAT | reads it | not one constant | [23] |
| `MiniGame.Enemies.Trigger` | BYTE | reads it | stamps `0` | [32] |
| `MiniGame.Obstacles` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Obstacles.Name` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Obstacles.Scripts` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Obstacles.Scripts.OnCreate` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Obstacles.Scripts.OnHeartbeat` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Obstacles.Scripts.OnAnimEvent` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Obstacles.Scripts.OnHitBullet` | CResRef | reads it | stamps `""` | [19] |
| `MiniGame.Obstacles.Scripts.OnHitFollower` | CResRef | reads it | stamps `""` | [19] |
| `DisableTransit` | BYTE | never reads it: are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant | [10] |
| `NoHangBack` | BYTE | never reads it: are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant | [10] |
| `PlayerOnly` | BYTE | reads it | **NOT EXAMINED** |  |
| `PlayerVsPlayer` | BYTE | never reads it: are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant | [10] |
| `Grass_Emissive` | DWORD | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtyARGBOne` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtySizeOne` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtyFormulaOne` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtyFuncOne` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtyARGBTwo` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtySizeTwo` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtyFormulaTwo` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtyFuncTwo` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtyARGBThree` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtySizeThree` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtyFormulaThre` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |
| `DirtyFuncThree` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | [10] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. are.md: an unconditional literal default at the read site, no presence check
2. are.md: an empty-string default, then lowercased through SetTag either way
3. are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction
4. are.md: RestrictMode follows the carry-over mechanism and the constructor zero-initializes it before LoadAreaHeader's single pass runs
5. are.md: fog ranges default to an immense 10000.0, clamped to >= 0.0
6. are.md: the constructor sets 1 but the read stamps a hardcoded literal 0, so an area missing this loads with the cycle off; the constructor default is never reachable through this load path
7. are.md: AlphaTest defaults to 0.2, not the 0.0 older tools assume
8. are.md: StealthXPCurrent's own read chains off StealthXPMax rather than its own prior value, so no literal describes the absent case
9. are.md: the PartSounds loop processes every index regardless, and each entry field is an unconditional default with no per-entry presence gate
10. are.md: nothing reads this, so there is no absent-value for a reader to hold
11. are.md: MapResX reads an unconditional literal 0, and that same 0 is then tested as a gating sentinel; if it holds, NorthAxis/MapPt*/WorldPt* are never read at all
12. are.md: MapZoom evaluates to a default scaling scalar of 1, not 0
13. are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero
14. minigame_deep_dive.md: the MiniGame struct configures an optional subsystem gated on its own Type field, so an omitted struct builds no minigame rather than resolving a value
15. minigame_deep_dive.md: the read's default fails its own apply gate, so the object's already-constructed value is left untouched; the page does not name that constructed value
16. minigame_deep_dive.md: Invince_Period defaults to 0.0 and is applied whenever the read value is >= 0.0, which is trivially true
17. minigame_deep_dive.md: Bump_Damage defaults to 0, written unconditionally with no gate
18. minigame_deep_dive.md: Num_Loops passes a default sentinel of -10 unconditionally into a virtual setter whose own absence handling was not traced further
19. minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value
20. minigame_deep_dive.md: LoadSounds reads Engine and Death, both defaulting to empty CResRef and always written
21. minigame_deep_dive.md: BankID is read with a default of 0xffffffff if absent, and the build gate checks the resolved value against that same literal
22. minigame_deep_dive.md: Gun_Model defaults empty and is gated by resref validity; invalid or absent aborts the whole bank
23. minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created
24. minigame_deep_dive.md: default empty, read unconditionally once Target_Type has succeeded
25. minigame_deep_dive.md: Fire_Sound defaults empty and is read unconditionally after the Bullet struct completes
26. minigame_deep_dive.md: the movement table gives Minimum_Speed a default sentinel of -1.0 applied only if >= 0.0, so the gate fails and the constructed value stands; the page does not name it
27. minigame_deep_dive.md: Maximum_Speed defaults to 100.0, applied only if >= 0.0, which is effectively always
28. minigame_deep_dive.md: the raw Accel_Secs field is never stored; only the acceleration derived from it and the speed pair is kept
29. minigame_deep_dive.md: the tunnel bounds default to 0.0 each, written unconditionally with no carry-over gate
30. minigame_deep_dive.md: the start offsets default to 0.0 each, fed to SetOrigin unconditionally
31. minigame_deep_dive.md: the target offsets default to 0.0 each, unconditional
32. minigame_deep_dive.md: Trigger defaults to 0 when absent and that default is applied unconditionally, the read's presence flag never inspected
