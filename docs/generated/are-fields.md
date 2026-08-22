<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `Rooms[].ForceRating` | INT | never reads it: neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build | not one constant; we substitute `0` |
| `Rooms[].DisableWeather` | BYTE | never reads it: neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build | not one constant; we substitute `0` |
| `DisableTransit` | BYTE | never reads it: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant; we substitute `0` |
| `NoHangBack` | BYTE | never reads it: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant; we substitute `0` |
| `PlayerVsPlayer` | BYTE | never reads it: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant; we substitute `0` |
| `Grass_Emissive` | DWORD | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtyARGBOne` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtySizeOne` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtyFormulaOne` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtyFuncOne` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtyARGBTwo` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtySizeTwo` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtyFormulaTwo` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtyFuncTwo` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtyARGBThree` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtySizeThree` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtyFormulaThre` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |
| `DirtyFuncThree` | INT | never reads it: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant; we substitute `0` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `ID` | INT | stamps `0` |
| `Creator_ID` | INT | stamps `0` |
| `Version` | DWORD | stamps `0` |
| `Comments` | CExoString | stamps `""` |
| `Name` | CExoLocString | stamps `empty` |
| `Tag` | CExoString | stamps `""` |
| `OnHeartbeat` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `OnUserDefined` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `OnEnter` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `OnExit` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Flags` | DWORD | stamps `0` |
| `CameraStyle` | INT | stamps `0` |
| `DefaultEnvMap` | CResRef | stamps `""` |
| `Unescapable` | BYTE | keeps `0` |
| `RestrictMode` | BYTE | keeps `0` |
| `ChanceRain` | INT | stamps `0` |
| `ChanceSnow` | INT | stamps `0` |
| `ChanceLightning` | INT | stamps `0` |
| `WindPower` | INT | stamps `0` |
| `ChanceFog` | INT | stamps `0` |
| `MoonAmbientColor` | DWORD | stamps `0` |
| `MoonDiffuseColor` | DWORD | stamps `0` |
| `MoonFogColor` | DWORD | stamps `0` |
| `SunAmbientColor` | DWORD | stamps `0` |
| `SunDiffuseColor` | DWORD | stamps `0` |
| `SunFogColor` | DWORD | stamps `0` |
| `DynAmbientColor` | DWORD | stamps `0` |
| `MoonFogNear` | FLOAT | stamps `10000.0` |
| `MoonFogFar` | FLOAT | stamps `10000.0` |
| `SunFogNear` | FLOAT | stamps `10000.0` |
| `SunFogFar` | FLOAT | stamps `10000.0` |
| `MoonFogOn` | BYTE | stamps `0` |
| `SunFogOn` | BYTE | stamps `0` |
| `MoonShadows` | BYTE | stamps `0` |
| `SunShadows` | BYTE | stamps `0` |
| `DayNightCycle` | BYTE | stamps `0` |
| `IsNight` | BYTE | stamps `0` |
| `ShadowOpacity` | BYTE | stamps `0` |
| `LightingScheme` | BYTE | stamps `0` |
| `NoRest` | BYTE | keeps `0` |
| `ModSpotCheck` | INT | stamps `0` |
| `ModListenCheck` | INT | stamps `0` |
| `Grass_Diffuse` | DWORD | stamps `0` |
| `Grass_Ambient` | DWORD | stamps `0` |
| `Grass_Density` | FLOAT | stamps `0.0` |
| `Grass_QuadSize` | FLOAT | stamps `0.0` |
| `Grass_TexName` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Grass_Prob_LL` | FLOAT | stamps `0.0` |
| `Grass_Prob_LR` | FLOAT | stamps `0.0` |
| `Grass_Prob_UL` | FLOAT | stamps `0.0` |
| `Grass_Prob_UR` | FLOAT | stamps `0.0` |
| `AlphaTest` | FLOAT | stamps `0.2` |
| `StealthXPMax` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `StealthXPCurrent` | DWORD | not one constant; our reader works it out from other fields |
| `StealthXPLoss` | DWORD | keeps `0` |
| `StealthXPEnabled` | BYTE | keeps `0` |
| `TransPending` | BYTE | keeps `0` |
| `TransPendNextID` | BYTE | keeps `0` |
| `TransPendCurrID` | BYTE | keeps `0` |
| `LoadScreenID` | WORD | stamps `0` |
| `Rooms` | List | **NOT EXAMINED**; we substitute `container` |
| `Rooms[].PartSounds` | List | not one constant; we substitute `container` |
| `Rooms[].PartSounds[].Looping` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Rooms[].PartSounds[].ModelPart` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Rooms[].PartSounds[].OmenEvent` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Rooms[].PartSounds[].Sound` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Rooms[].RoomName` | CExoString | stamps `""` |
| `Rooms[].EnvAudio` | INT | stamps `0` |
| `Rooms[].AmbientScale` | FLOAT | stamps `0.0` |
| `Expansion_List` | List | **NOT EXAMINED**; we substitute `container` |
| `Expansion_List[].Expansion_Name` | CExoLocString | stamps `empty` |
| `Expansion_List[].Expansion_ID` | INT | stamps `0` |
| `Map` | Struct | **NOT EXAMINED**; we substitute `container` |
| `Map.MapResX` | INT | stamps `0` |
| `Map.NorthAxis` | INT | stamps `0` |
| `Map.MapZoom` | INT | stamps `1` |
| `Map.MapPt1X` | FLOAT | stamps `0.0` |
| `Map.MapPt1Y` | FLOAT | stamps `0.0` |
| `Map.MapPt2X` | FLOAT | stamps `0.0` |
| `Map.MapPt2Y` | FLOAT | stamps `0.0` |
| `Map.WorldPt1X` | FLOAT | stamps `0.0` |
| `Map.WorldPt1Y` | FLOAT | stamps `0.0` |
| `Map.WorldPt2X` | FLOAT | stamps `0.0` |
| `Map.WorldPt2Y` | FLOAT | stamps `0.0` |
| `MiniGame` | Struct | not one constant; the field holds the absence |
| `MiniGame.Type` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `MiniGame.MovementPerSec` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `MiniGame.LateralAccel` | FLOAT | **NOT EXAMINED**; we substitute `60.0` |
| `MiniGame.Bump_Plane` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `MiniGame.DoBumping` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `MiniGame.UseInertia` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `MiniGame.DOF` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `MiniGame.Music` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `MiniGame.Far_Clip` | FLOAT | **NOT EXAMINED**; we substitute `100.0` |
| `MiniGame.Near_Clip` | FLOAT | **NOT EXAMINED**; we substitute `0.1` |
| `MiniGame.CameraViewAngle` | FLOAT | **NOT EXAMINED**; we substitute `65.0` |
| `MiniGame.Player` | Struct | **NOT EXAMINED**; the field holds the absence |
| `MiniGame.Player.Camera` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `MiniGame.Player.CameraRotate` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `MiniGame.Player.Minimum_Speed` | FLOAT | the page does not say; we substitute `-1.0` |
| `MiniGame.Player.Maximum_Speed` | FLOAT | stamps `100.0` |
| `MiniGame.Player.Accel_Secs` | FLOAT | not one constant; we substitute `-1.0` |
| `MiniGame.Player.TunnelXPos` | FLOAT | stamps `0.0` |
| `MiniGame.Player.TunnelXNeg` | FLOAT | stamps `0.0` |
| `MiniGame.Player.TunnelYPos` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `MiniGame.Player.TunnelYNeg` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `MiniGame.Player.TunnelZPos` | FLOAT | stamps `0.0` |
| `MiniGame.Player.TunnelZNeg` | FLOAT | stamps `0.0` |
| `MiniGame.Player.TunnelInfinite` | Vector3 | **NOT EXAMINED**; we substitute `(0.0, 0.0, 0.0)` |
| `MiniGame.Player.Start_Offset_X` | FLOAT | stamps `0.0` |
| `MiniGame.Player.Start_Offset_Y` | FLOAT | stamps `0.0` |
| `MiniGame.Player.Start_Offset_Z` | FLOAT | stamps `0.0` |
| `MiniGame.Player.Target_Offset_X` | FLOAT | stamps `0.0` |
| `MiniGame.Player.Target_Offset_Y` | FLOAT | stamps `0.0` |
| `MiniGame.Player.Target_Offset_Z` | FLOAT | stamps `0.0` |
| `MiniGame.Player.Models` | List | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Player.Models[].Model` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `MiniGame.Player.Models[].RotatingModel` | BYTE | **NOT EXAMINED**; we substitute `1` |
| `MiniGame.Player.Track` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `MiniGame.Player.Hit_Points` | DWORD | the page does not say; we substitute `0` |
| `MiniGame.Player.Max_HPs` | DWORD | the page does not say; we substitute `0` |
| `MiniGame.Player.Sphere_Radius` | FLOAT | the page does not say; we substitute `-1.0` |
| `MiniGame.Player.Invince_Period` | FLOAT | stamps `0.0` |
| `MiniGame.Player.Bump_Damage` | INT | stamps `0` |
| `MiniGame.Player.Num_Loops` | INT | the page does not say; we substitute `-10` |
| `MiniGame.Player.Scripts` | Struct | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Player.Scripts.OnDamage` | CResRef | stamps `""` |
| `MiniGame.Player.Scripts.OnDeath` | CResRef | stamps `""` |
| `MiniGame.Player.Scripts.OnFire` | CResRef | stamps `""` |
| `MiniGame.Player.Scripts.OnHitObstacle` | CResRef | stamps `""` |
| `MiniGame.Player.Scripts.OnTrackLoop` | CResRef | stamps `""` |
| `MiniGame.Player.Scripts.OnCreate` | CResRef | stamps `""` |
| `MiniGame.Player.Scripts.OnHeartbeat` | CResRef | stamps `""` |
| `MiniGame.Player.Scripts.OnAnimEvent` | CResRef | stamps `""` |
| `MiniGame.Player.Scripts.OnHitBullet` | CResRef | stamps `""` |
| `MiniGame.Player.Scripts.OnHitFollower` | CResRef | stamps `""` |
| `MiniGame.Player.Sounds` | Struct | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Player.Sounds.Engine` | CResRef | stamps `""` |
| `MiniGame.Player.Sounds.Death` | CResRef | stamps `""` |
| `MiniGame.Player.Gun_Banks` | List | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Player.Gun_Banks[].BankID` **(required)** | DWORD | stamps `4294967295` |
| `MiniGame.Player.Gun_Banks[].Gun_Model` **(required)** | CResRef | not one constant; we substitute `""` |
| `MiniGame.Player.Gun_Banks[].Bullet` | Struct | **NOT EXAMINED**; the field holds the absence |
| `MiniGame.Player.Gun_Banks[].Bullet.Damage` **(required)** | DWORD | not one constant; we substitute `0` |
| `MiniGame.Player.Gun_Banks[].Bullet.Lifespan` **(required)** | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Player.Gun_Banks[].Bullet.Rate_Of_Fire` **(required)** | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Player.Gun_Banks[].Bullet.Speed` **(required)** | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Player.Gun_Banks[].Bullet.Target_Type` **(required)** | DWORD | not one constant; we substitute `0` |
| `MiniGame.Player.Gun_Banks[].Bullet.Bullet_Model` | CResRef | stamps `""` |
| `MiniGame.Player.Gun_Banks[].Bullet.Collision_Sound` | CResRef | stamps `""` |
| `MiniGame.Player.Gun_Banks[].Fire_Sound` | CResRef | stamps `""` |
| `MiniGame.Player.Gun_Banks[].Sensing_Radius` | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Player.Gun_Banks[].Horiz_Spread` | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Player.Gun_Banks[].Vert_Spread` | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Player.Gun_Banks[].Inaccuracy` | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Mouse` | Struct | not one constant; the field holds the absence |
| `MiniGame.Mouse.AxisX` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `MiniGame.Mouse.AxisY` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `MiniGame.Mouse.FlipAxisX` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `MiniGame.Mouse.FlipAxisY` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `MiniGame.Enemies` | List | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Enemies[].Trigger` | BYTE | stamps `0` |
| `MiniGame.Enemies[].Models` | List | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Enemies[].Models[].Model` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `MiniGame.Enemies[].Models[].RotatingModel` | BYTE | **NOT EXAMINED**; we substitute `1` |
| `MiniGame.Enemies[].Track` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `MiniGame.Enemies[].Hit_Points` | DWORD | the page does not say; we substitute `0` |
| `MiniGame.Enemies[].Max_HPs` | DWORD | the page does not say; we substitute `0` |
| `MiniGame.Enemies[].Sphere_Radius` | FLOAT | the page does not say; we substitute `-1.0` |
| `MiniGame.Enemies[].Invince_Period` | FLOAT | stamps `0.0` |
| `MiniGame.Enemies[].Bump_Damage` | INT | stamps `0` |
| `MiniGame.Enemies[].Num_Loops` | INT | the page does not say; we substitute `-10` |
| `MiniGame.Enemies[].Scripts` | Struct | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Enemies[].Scripts.OnDamage` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Scripts.OnDeath` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Scripts.OnFire` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Scripts.OnHitObstacle` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Scripts.OnTrackLoop` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Scripts.OnCreate` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Scripts.OnHeartbeat` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Scripts.OnAnimEvent` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Scripts.OnHitBullet` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Scripts.OnHitFollower` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Sounds` | Struct | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Enemies[].Sounds.Engine` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Sounds.Death` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Gun_Banks` | List | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Enemies[].Gun_Banks[].BankID` **(required)** | DWORD | stamps `4294967295` |
| `MiniGame.Enemies[].Gun_Banks[].Gun_Model` **(required)** | CResRef | not one constant; we substitute `""` |
| `MiniGame.Enemies[].Gun_Banks[].Bullet` | Struct | **NOT EXAMINED**; the field holds the absence |
| `MiniGame.Enemies[].Gun_Banks[].Bullet.Damage` **(required)** | DWORD | not one constant; we substitute `0` |
| `MiniGame.Enemies[].Gun_Banks[].Bullet.Lifespan` **(required)** | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Enemies[].Gun_Banks[].Bullet.Rate_Of_Fire` **(required)** | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Enemies[].Gun_Banks[].Bullet.Speed` **(required)** | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Enemies[].Gun_Banks[].Bullet.Target_Type` **(required)** | DWORD | not one constant; we substitute `0` |
| `MiniGame.Enemies[].Gun_Banks[].Bullet.Bullet_Model` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Gun_Banks[].Bullet.Collision_Sound` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Gun_Banks[].Fire_Sound` | CResRef | stamps `""` |
| `MiniGame.Enemies[].Gun_Banks[].Sensing_Radius` | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Enemies[].Gun_Banks[].Horiz_Spread` | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Enemies[].Gun_Banks[].Vert_Spread` | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Enemies[].Gun_Banks[].Inaccuracy` | FLOAT | not one constant; we substitute `0.0` |
| `MiniGame.Obstacles` | List | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Obstacles[].Name` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `MiniGame.Obstacles[].Scripts` | Struct | **NOT EXAMINED**; we substitute `container` |
| `MiniGame.Obstacles[].Scripts.OnCreate` | CResRef | stamps `""` |
| `MiniGame.Obstacles[].Scripts.OnHeartbeat` | CResRef | stamps `""` |
| `MiniGame.Obstacles[].Scripts.OnAnimEvent` | CResRef | stamps `""` |
| `MiniGame.Obstacles[].Scripts.OnHitBullet` | CResRef | stamps `""` |
| `MiniGame.Obstacles[].Scripts.OnHitFollower` | CResRef | stamps `""` |
| `PlayerOnly` | BYTE | **NOT EXAMINED**; we substitute `0` |

