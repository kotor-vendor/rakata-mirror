<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `ID` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `Creator_ID` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `Version` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `Comments` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `Name` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [1] |
| `Tag` | CExoString | **NOT EXAMINED** | stamps `""` | [2] |
| `OnHeartbeat` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `OnUserDefined` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `OnEnter` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `OnExit` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Flags` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `CameraStyle` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `DefaultEnvMap` | CResRef | **NOT EXAMINED** | stamps `""` | [1] |
| `Unescapable` | BYTE | **NOT EXAMINED** | keeps `0` | [3] |
| `RestrictMode` | BYTE | **NOT EXAMINED** | keeps `0` | [4] |
| `ChanceRain` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `ChanceSnow` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `ChanceLightning` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `WindPower` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `ChanceFog` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `MoonAmbientColor` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `MoonDiffuseColor` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `MoonFogColor` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `SunAmbientColor` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `SunDiffuseColor` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `SunFogColor` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `DynAmbientColor` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `MoonFogNear` | FLOAT | **NOT EXAMINED** | stamps `10000.0` | [5] |
| `MoonFogFar` | FLOAT | **NOT EXAMINED** | stamps `10000.0` | [5] |
| `SunFogNear` | FLOAT | **NOT EXAMINED** | stamps `10000.0` | [5] |
| `SunFogFar` | FLOAT | **NOT EXAMINED** | stamps `10000.0` | [5] |
| `MoonFogOn` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `SunFogOn` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `MoonShadows` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `SunShadows` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `DayNightCycle` | BYTE | **NOT EXAMINED** | stamps `0` | [6] |
| `IsNight` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `ShadowOpacity` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `LightingScheme` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `NoRest` | BYTE | **NOT EXAMINED** | keeps `0` | [3] |
| `ModSpotCheck` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `ModListenCheck` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `Grass_Diffuse` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `Grass_Ambient` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `Grass_Density` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `Grass_QuadSize` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `Grass_TexName` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Grass_Prob_LL` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `Grass_Prob_LR` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `Grass_Prob_UL` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `Grass_Prob_UR` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `AlphaTest` | FLOAT | **NOT EXAMINED** | stamps `0.2` | [7] |
| `StealthXPMax` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StealthXPCurrent` | DWORD | **NOT EXAMINED** | not one constant | [8] |
| `StealthXPLoss` | DWORD | **NOT EXAMINED** | keeps `0` | [3] |
| `StealthXPEnabled` | BYTE | **NOT EXAMINED** | keeps `0` | [3] |
| `TransPending` | BYTE | **NOT EXAMINED** | keeps `0` | [3] |
| `TransPendNextID` | BYTE | **NOT EXAMINED** | keeps `0` | [3] |
| `TransPendCurrID` | BYTE | **NOT EXAMINED** | keeps `0` | [3] |
| `LoadScreenID` | WORD | **NOT EXAMINED** | stamps `0` | [1] |
| `Rooms` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Rooms.PartSounds` | List | **NOT EXAMINED** | not one constant | [9] |
| `Rooms.RoomName` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `Rooms.EnvAudio` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `Rooms.AmbientScale` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `Rooms.ForceRating` | INT | never reads it: are.md: neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build | not one constant | [10] |
| `Rooms.DisableWeather` | BYTE | never reads it: are.md: neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build | not one constant | [10] |
| `Expansion_List` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Expansion_List.Expansion_Name` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [1] |
| `Expansion_List.Expansion_ID` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `Map` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Map.MapResX` | INT | **NOT EXAMINED** | stamps `0` | [11] |
| `Map.NorthAxis` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `Map.MapZoom` | INT | **NOT EXAMINED** | stamps `1` | [12] |
| `Map.MapPt1X` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [13] |
| `Map.MapPt1Y` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [13] |
| `Map.MapPt2X` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [13] |
| `Map.MapPt2Y` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [13] |
| `Map.WorldPt1X` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [13] |
| `Map.WorldPt1Y` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [13] |
| `Map.WorldPt2X` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [13] |
| `Map.WorldPt2Y` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [13] |
| `MiniGame` | Struct | **NOT EXAMINED** | not one constant | [14] |
| `MiniGame.Type` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.MovementPerSec` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.LateralAccel` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Bump_Plane` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.DoBumping` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.UseInertia` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.DOF` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Music` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Far_Clip` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Near_Clip` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.CameraViewAngle` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Models` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Models.Model` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Models.RotatingModel` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Track` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Hit_Points` | DWORD | **NOT EXAMINED** | the page does not say | [15] |
| `MiniGame.Player.Max_HPs` | DWORD | **NOT EXAMINED** | the page does not say | [15] |
| `MiniGame.Player.Sphere_Radius` | FLOAT | **NOT EXAMINED** | the page does not say | [15] |
| `MiniGame.Player.Invince_Period` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [16] |
| `MiniGame.Player.Bump_Damage` | INT | **NOT EXAMINED** | stamps `0` | [17] |
| `MiniGame.Player.Num_Loops` | INT | **NOT EXAMINED** | the page does not say | [18] |
| `MiniGame.Player.Scripts` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Scripts.OnCreate` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnHeartbeat` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnAnimEvent` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnHitBullet` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnHitFollower` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnDamage` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnDeath` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnFire` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnHitObstacle` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Player.Scripts.OnTrackLoop` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Player.Sounds` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Sounds.Engine` | CResRef | **NOT EXAMINED** | stamps `""` | [20] |
| `MiniGame.Player.Sounds.Death` | CResRef | **NOT EXAMINED** | stamps `""` | [20] |
| `MiniGame.Player.Gun_Banks` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Gun_Banks.BankID` | DWORD | **NOT EXAMINED**. **Required** | stamps `4294967295` | [21] |
| `MiniGame.Player.Gun_Banks.Gun_Model` | CResRef | **NOT EXAMINED**. **Required** | not one constant | [22] |
| `MiniGame.Player.Gun_Banks.Bullet` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Gun_Banks.Bullet.Damage` | DWORD | **NOT EXAMINED**. **Required** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Bullet.Lifespan` | FLOAT | **NOT EXAMINED**. **Required** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Bullet.Rate_Of_Fire` | FLOAT | **NOT EXAMINED**. **Required** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Bullet.Speed` | FLOAT | **NOT EXAMINED**. **Required** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Bullet.Target_Type` | DWORD | **NOT EXAMINED**. **Required** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Bullet.Bullet_Model` | CResRef | **NOT EXAMINED** | stamps `""` | [24] |
| `MiniGame.Player.Gun_Banks.Bullet.Collision_Sound` | CResRef | **NOT EXAMINED** | stamps `""` | [24] |
| `MiniGame.Player.Gun_Banks.Fire_Sound` | CResRef | **NOT EXAMINED** | stamps `""` | [25] |
| `MiniGame.Player.Gun_Banks.Sensing_Radius` | FLOAT | **NOT EXAMINED** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Horiz_Spread` | FLOAT | **NOT EXAMINED** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Vert_Spread` | FLOAT | **NOT EXAMINED** | not one constant | [23] |
| `MiniGame.Player.Gun_Banks.Inaccuracy` | FLOAT | **NOT EXAMINED** | not one constant | [23] |
| `MiniGame.Player.Camera` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.CameraRotate` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Minimum_Speed` | FLOAT | **NOT EXAMINED** | the page does not say | [26] |
| `MiniGame.Player.Maximum_Speed` | FLOAT | **NOT EXAMINED** | stamps `100.0` | [27] |
| `MiniGame.Player.Accel_Secs` | FLOAT | **NOT EXAMINED** | not one constant | [28] |
| `MiniGame.Player.TunnelXPos` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [29] |
| `MiniGame.Player.TunnelXNeg` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [29] |
| `MiniGame.Player.TunnelYPos` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.TunnelYNeg` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.TunnelZPos` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [29] |
| `MiniGame.Player.TunnelZNeg` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [29] |
| `MiniGame.Player.TunnelInfinite` | Vector3 | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Player.Start_Offset_X` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [30] |
| `MiniGame.Player.Start_Offset_Y` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [30] |
| `MiniGame.Player.Start_Offset_Z` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [30] |
| `MiniGame.Player.Target_Offset_X` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [31] |
| `MiniGame.Player.Target_Offset_Y` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [31] |
| `MiniGame.Player.Target_Offset_Z` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [31] |
| `MiniGame.Mouse` | Struct | **NOT EXAMINED** | not one constant | [14] |
| `MiniGame.Mouse.AxisX` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Mouse.AxisY` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Mouse.FlipAxisX` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Mouse.FlipAxisY` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Enemies` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Models` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Models.Model` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Models.RotatingModel` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Track` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Hit_Points` | DWORD | **NOT EXAMINED** | the page does not say | [15] |
| `MiniGame.Enemies.Max_HPs` | DWORD | **NOT EXAMINED** | the page does not say | [15] |
| `MiniGame.Enemies.Sphere_Radius` | FLOAT | **NOT EXAMINED** | the page does not say | [15] |
| `MiniGame.Enemies.Invince_Period` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [16] |
| `MiniGame.Enemies.Bump_Damage` | INT | **NOT EXAMINED** | stamps `0` | [17] |
| `MiniGame.Enemies.Num_Loops` | INT | **NOT EXAMINED** | the page does not say | [18] |
| `MiniGame.Enemies.Scripts` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Scripts.OnCreate` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnHeartbeat` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnAnimEvent` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnHitBullet` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnHitFollower` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnDamage` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnDeath` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnFire` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnHitObstacle` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Enemies.Scripts.OnTrackLoop` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Enemies.Sounds` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Sounds.Engine` | CResRef | **NOT EXAMINED** | stamps `""` | [20] |
| `MiniGame.Enemies.Sounds.Death` | CResRef | **NOT EXAMINED** | stamps `""` | [20] |
| `MiniGame.Enemies.Gun_Banks` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Gun_Banks.BankID` | DWORD | **NOT EXAMINED**. **Required** | stamps `4294967295` | [21] |
| `MiniGame.Enemies.Gun_Banks.Gun_Model` | CResRef | **NOT EXAMINED**. **Required** | not one constant | [22] |
| `MiniGame.Enemies.Gun_Banks.Bullet` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Gun_Banks.Bullet.Damage` | DWORD | **NOT EXAMINED**. **Required** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Lifespan` | FLOAT | **NOT EXAMINED**. **Required** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Rate_Of_Fire` | FLOAT | **NOT EXAMINED**. **Required** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Speed` | FLOAT | **NOT EXAMINED**. **Required** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Target_Type` | DWORD | **NOT EXAMINED**. **Required** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Bullet_Model` | CResRef | **NOT EXAMINED** | stamps `""` | [24] |
| `MiniGame.Enemies.Gun_Banks.Bullet.Collision_Sound` | CResRef | **NOT EXAMINED** | stamps `""` | [24] |
| `MiniGame.Enemies.Gun_Banks.Fire_Sound` | CResRef | **NOT EXAMINED** | stamps `""` | [25] |
| `MiniGame.Enemies.Gun_Banks.Sensing_Radius` | FLOAT | **NOT EXAMINED** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Horiz_Spread` | FLOAT | **NOT EXAMINED** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Vert_Spread` | FLOAT | **NOT EXAMINED** | not one constant | [23] |
| `MiniGame.Enemies.Gun_Banks.Inaccuracy` | FLOAT | **NOT EXAMINED** | not one constant | [23] |
| `MiniGame.Enemies.Trigger` | BYTE | **NOT EXAMINED** | stamps `0` | [32] |
| `MiniGame.Obstacles` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Obstacles.Name` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Obstacles.Scripts` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `MiniGame.Obstacles.Scripts.OnCreate` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Obstacles.Scripts.OnHeartbeat` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Obstacles.Scripts.OnAnimEvent` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Obstacles.Scripts.OnHitBullet` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `MiniGame.Obstacles.Scripts.OnHitFollower` | CResRef | **NOT EXAMINED** | stamps `""` | [19] |
| `DisableTransit` | BYTE | never reads it: are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant | [10] |
| `NoHangBack` | BYTE | never reads it: are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant | [10] |
| `PlayerOnly` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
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
