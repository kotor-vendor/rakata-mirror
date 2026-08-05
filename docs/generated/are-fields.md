<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `ID` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `Creator_ID` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `Version` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `Comments` | CExoString | reads it | stamps `""` | are.md: an unconditional literal default at the read site, no presence check |
| `Name` | CExoLocString | reads it | stamps `empty` | are.md: an unconditional literal default at the read site, no presence check |
| `Tag` | CExoString | reads it | stamps `""` | are.md: an empty-string default, then lowercased through SetTag either way |
| `OnHeartbeat` | CResRef | reads it | **NOT EXAMINED** |  |
| `OnUserDefined` | CResRef | reads it | **NOT EXAMINED** |  |
| `OnEnter` | CResRef | reads it | **NOT EXAMINED** |  |
| `OnExit` | CResRef | reads it | **NOT EXAMINED** |  |
| `Flags` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `CameraStyle` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `DefaultEnvMap` | CResRef | reads it | stamps `""` | are.md: an unconditional literal default at the read site, no presence check |
| `Unescapable` | BYTE | reads it | keeps `0` | are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction |
| `RestrictMode` | BYTE | reads it | keeps `0` | are.md: RestrictMode follows the carry-over mechanism and the constructor zero-initializes it before LoadAreaHeader's single pass runs |
| `ChanceRain` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `ChanceSnow` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `ChanceLightning` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `WindPower` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `ChanceFog` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `MoonAmbientColor` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `MoonDiffuseColor` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `MoonFogColor` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `SunAmbientColor` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `SunDiffuseColor` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `SunFogColor` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `DynAmbientColor` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `MoonFogNear` | FLOAT | reads it | stamps `10000.0` | are.md: fog ranges default to an immense 10000.0, clamped to >= 0.0 |
| `MoonFogFar` | FLOAT | reads it | stamps `10000.0` | are.md: fog ranges default to an immense 10000.0, clamped to >= 0.0 |
| `SunFogNear` | FLOAT | reads it | stamps `10000.0` | are.md: fog ranges default to an immense 10000.0, clamped to >= 0.0 |
| `SunFogFar` | FLOAT | reads it | stamps `10000.0` | are.md: fog ranges default to an immense 10000.0, clamped to >= 0.0 |
| `MoonFogOn` | BYTE | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `SunFogOn` | BYTE | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `MoonShadows` | BYTE | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `SunShadows` | BYTE | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `DayNightCycle` | BYTE | reads it | stamps `0` | are.md: the constructor sets 1 but the read stamps a hardcoded literal 0, so an area missing this loads with the cycle off; the constructor default is never reachable through this load path |
| `IsNight` | BYTE | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `ShadowOpacity` | BYTE | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `LightingScheme` | BYTE | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `NoRest` | BYTE | reads it | keeps `0` | are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction |
| `ModSpotCheck` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `ModListenCheck` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `Grass_Diffuse` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `Grass_Ambient` | DWORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `Grass_Density` | FLOAT | reads it | stamps `0.0` | are.md: an unconditional literal default at the read site, no presence check |
| `Grass_QuadSize` | FLOAT | reads it | stamps `0.0` | are.md: an unconditional literal default at the read site, no presence check |
| `Grass_TexName` | CResRef | reads it | **NOT EXAMINED** |  |
| `Grass_Prob_LL` | FLOAT | reads it | stamps `0.0` | are.md: an unconditional literal default at the read site, no presence check |
| `Grass_Prob_LR` | FLOAT | reads it | stamps `0.0` | are.md: an unconditional literal default at the read site, no presence check |
| `Grass_Prob_UL` | FLOAT | reads it | stamps `0.0` | are.md: an unconditional literal default at the read site, no presence check |
| `Grass_Prob_UR` | FLOAT | reads it | stamps `0.0` | are.md: an unconditional literal default at the read site, no presence check |
| `AlphaTest` | FLOAT | reads it | stamps `0.2` | are.md: AlphaTest defaults to 0.2, not the 0.0 older tools assume |
| `StealthXPMax` | DWORD | reads it | **NOT EXAMINED** |  |
| `StealthXPCurrent` | DWORD | reads it | not one constant | are.md: StealthXPCurrent's own read chains off StealthXPMax rather than its own prior value, so no literal describes the absent case |
| `StealthXPLoss` | DWORD | reads it | keeps `0` | are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction |
| `StealthXPEnabled` | BYTE | reads it | keeps `0` | are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction |
| `TransPending` | BYTE | reads it | keeps `0` | are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction |
| `TransPendNextID` | BYTE | reads it | keeps `0` | are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction |
| `TransPendCurrID` | BYTE | reads it | keeps `0` | are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction |
| `LoadScreenID` | WORD | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `Rooms` | List | reads it | **NOT EXAMINED** |  |
| `Rooms.PartSounds` | List | reads it | not one constant | are.md: the PartSounds loop processes every index regardless, and each entry field is an unconditional default with no per-entry presence gate |
| `Rooms.RoomName` | CExoString | reads it | stamps `""` | are.md: an unconditional literal default at the read site, no presence check |
| `Rooms.EnvAudio` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `Rooms.AmbientScale` | FLOAT | reads it | stamps `0.0` | are.md: an unconditional literal default at the read site, no presence check |
| `Rooms.ForceRating` | INT | never reads it: are.md: neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `Rooms.DisableWeather` | BYTE | never reads it: are.md: neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `Expansion_List` | List | reads it | **NOT EXAMINED** |  |
| `Expansion_List.Expansion_Name` | CExoLocString | reads it | stamps `empty` | are.md: an unconditional literal default at the read site, no presence check |
| `Expansion_List.Expansion_ID` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `Map` | Struct | reads it | **NOT EXAMINED** |  |
| `Map.MapResX` | INT | reads it | stamps `0` | are.md: MapResX reads an unconditional literal 0, and that same 0 is then tested as a gating sentinel; if it holds, NorthAxis/MapPt*/WorldPt* are never read at all |
| `Map.NorthAxis` | INT | reads it | stamps `0` | are.md: an unconditional literal default at the read site, no presence check |
| `Map.MapZoom` | INT | reads it | stamps `1` | are.md: MapZoom evaluates to a default scaling scalar of 1, not 0 |
| `Map.MapPt1X` | FLOAT | reads it | stamps `0.0` | are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero |
| `Map.MapPt1Y` | FLOAT | reads it | stamps `0.0` | are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero |
| `Map.MapPt2X` | FLOAT | reads it | stamps `0.0` | are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero |
| `Map.MapPt2Y` | FLOAT | reads it | stamps `0.0` | are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero |
| `Map.WorldPt1X` | FLOAT | reads it | stamps `0.0` | are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero |
| `Map.WorldPt1Y` | FLOAT | reads it | stamps `0.0` | are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero |
| `Map.WorldPt2X` | FLOAT | reads it | stamps `0.0` | are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero |
| `Map.WorldPt2Y` | FLOAT | reads it | stamps `0.0` | are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero |
| `MiniGame` | Struct | reads it | not one constant | minigame_deep_dive.md: the MiniGame struct configures an optional subsystem gated on its own Type field, so an omitted struct builds no minigame rather than resolving a value |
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
| `MiniGame.Player.Hit_Points` | DWORD | reads it | the page does not say | minigame_deep_dive.md: the read's default fails its own apply gate, so the object's already-constructed value is left untouched; the page does not name that constructed value |
| `MiniGame.Player.Max_HPs` | DWORD | reads it | the page does not say | minigame_deep_dive.md: the read's default fails its own apply gate, so the object's already-constructed value is left untouched; the page does not name that constructed value |
| `MiniGame.Player.Sphere_Radius` | FLOAT | reads it | the page does not say | minigame_deep_dive.md: the read's default fails its own apply gate, so the object's already-constructed value is left untouched; the page does not name that constructed value |
| `MiniGame.Player.Invince_Period` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: Invince_Period defaults to 0.0 and is applied whenever the read value is >= 0.0, which is trivially true |
| `MiniGame.Player.Bump_Damage` | INT | reads it | stamps `0` | minigame_deep_dive.md: Bump_Damage defaults to 0, written unconditionally with no gate |
| `MiniGame.Player.Num_Loops` | INT | reads it | the page does not say | minigame_deep_dive.md: Num_Loops passes a default sentinel of -10 unconditionally into a virtual setter whose own absence handling was not traced further |
| `MiniGame.Player.Scripts` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Scripts.OnCreate` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Player.Scripts.OnHeartbeat` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Player.Scripts.OnAnimEvent` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Player.Scripts.OnHitBullet` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Player.Scripts.OnHitFollower` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Player.Scripts.OnDamage` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Player.Scripts.OnDeath` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Player.Scripts.OnFire` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Player.Scripts.OnHitObstacle` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Player.Scripts.OnTrackLoop` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Player.Sounds` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Sounds.Engine` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: LoadSounds reads Engine and Death, both defaulting to empty CResRef and always written |
| `MiniGame.Player.Sounds.Death` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: LoadSounds reads Engine and Death, both defaulting to empty CResRef and always written |
| `MiniGame.Player.Gun_Banks` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Gun_Banks.BankID` | DWORD | reads it. **Required** | stamps `4294967295` | minigame_deep_dive.md: BankID is read with a default of 0xffffffff if absent, and the build gate checks the resolved value against that same literal |
| `MiniGame.Player.Gun_Banks.Gun_Model` | CResRef | reads it. **Required** | not one constant | minigame_deep_dive.md: Gun_Model defaults empty and is gated by resref validity; invalid or absent aborts the whole bank |
| `MiniGame.Player.Gun_Banks.Bullet` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Gun_Banks.Bullet.Damage` | DWORD | reads it. **Required** | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Player.Gun_Banks.Bullet.Lifespan` | FLOAT | reads it. **Required** | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Player.Gun_Banks.Bullet.Rate_Of_Fire` | FLOAT | reads it. **Required** | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Player.Gun_Banks.Bullet.Speed` | FLOAT | reads it. **Required** | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Player.Gun_Banks.Bullet.Target_Type` | DWORD | reads it. **Required** | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Player.Gun_Banks.Bullet.Bullet_Model` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: default empty, read unconditionally once Target_Type has succeeded |
| `MiniGame.Player.Gun_Banks.Bullet.Collision_Sound` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: default empty, read unconditionally once Target_Type has succeeded |
| `MiniGame.Player.Gun_Banks.Fire_Sound` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: Fire_Sound defaults empty and is read unconditionally after the Bullet struct completes |
| `MiniGame.Player.Gun_Banks.Sensing_Radius` | FLOAT | reads it | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Player.Gun_Banks.Horiz_Spread` | FLOAT | reads it | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Player.Gun_Banks.Vert_Spread` | FLOAT | reads it | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Player.Gun_Banks.Inaccuracy` | FLOAT | reads it | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Player.Camera` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.CameraRotate` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Minimum_Speed` | FLOAT | reads it | the page does not say | minigame_deep_dive.md: the movement table gives Minimum_Speed a default sentinel of -1.0 applied only if >= 0.0, so the gate fails and the constructed value stands; the page does not name it |
| `MiniGame.Player.Maximum_Speed` | FLOAT | reads it | stamps `100.0` | minigame_deep_dive.md: Maximum_Speed defaults to 100.0, applied only if >= 0.0, which is effectively always |
| `MiniGame.Player.Accel_Secs` | FLOAT | reads it | not one constant | minigame_deep_dive.md: the raw Accel_Secs field is never stored; only the acceleration derived from it and the speed pair is kept |
| `MiniGame.Player.TunnelXPos` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: the tunnel bounds default to 0.0 each, written unconditionally with no carry-over gate |
| `MiniGame.Player.TunnelXNeg` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: the tunnel bounds default to 0.0 each, written unconditionally with no carry-over gate |
| `MiniGame.Player.TunnelYPos` | FLOAT | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.TunnelYNeg` | FLOAT | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.TunnelZPos` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: the tunnel bounds default to 0.0 each, written unconditionally with no carry-over gate |
| `MiniGame.Player.TunnelZNeg` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: the tunnel bounds default to 0.0 each, written unconditionally with no carry-over gate |
| `MiniGame.Player.TunnelInfinite` | Vector | reads it | **NOT EXAMINED** |  |
| `MiniGame.Player.Start_Offset_X` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: the start offsets default to 0.0 each, fed to SetOrigin unconditionally |
| `MiniGame.Player.Start_Offset_Y` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: the start offsets default to 0.0 each, fed to SetOrigin unconditionally |
| `MiniGame.Player.Start_Offset_Z` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: the start offsets default to 0.0 each, fed to SetOrigin unconditionally |
| `MiniGame.Player.Target_Offset_X` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: the target offsets default to 0.0 each, unconditional |
| `MiniGame.Player.Target_Offset_Y` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: the target offsets default to 0.0 each, unconditional |
| `MiniGame.Player.Target_Offset_Z` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: the target offsets default to 0.0 each, unconditional |
| `MiniGame.Mouse` | Struct | reads it | not one constant | minigame_deep_dive.md: the MiniGame struct configures an optional subsystem gated on its own Type field, so an omitted struct builds no minigame rather than resolving a value |
| `MiniGame.Mouse.AxisX` | DWORD | reads it | **NOT EXAMINED** |  |
| `MiniGame.Mouse.AxisY` | DWORD | reads it | **NOT EXAMINED** |  |
| `MiniGame.Mouse.FlipAxisX` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.Mouse.FlipAxisY` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Models` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Models.Model` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Models.RotatingModel` | BYTE | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Track` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Hit_Points` | DWORD | reads it | the page does not say | minigame_deep_dive.md: the read's default fails its own apply gate, so the object's already-constructed value is left untouched; the page does not name that constructed value |
| `MiniGame.Enemies.Max_HPs` | DWORD | reads it | the page does not say | minigame_deep_dive.md: the read's default fails its own apply gate, so the object's already-constructed value is left untouched; the page does not name that constructed value |
| `MiniGame.Enemies.Sphere_Radius` | FLOAT | reads it | the page does not say | minigame_deep_dive.md: the read's default fails its own apply gate, so the object's already-constructed value is left untouched; the page does not name that constructed value |
| `MiniGame.Enemies.Invince_Period` | FLOAT | reads it | stamps `0.0` | minigame_deep_dive.md: Invince_Period defaults to 0.0 and is applied whenever the read value is >= 0.0, which is trivially true |
| `MiniGame.Enemies.Bump_Damage` | INT | reads it | stamps `0` | minigame_deep_dive.md: Bump_Damage defaults to 0, written unconditionally with no gate |
| `MiniGame.Enemies.Num_Loops` | INT | reads it | the page does not say | minigame_deep_dive.md: Num_Loops passes a default sentinel of -10 unconditionally into a virtual setter whose own absence handling was not traced further |
| `MiniGame.Enemies.Scripts` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Scripts.OnCreate` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Enemies.Scripts.OnHeartbeat` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Enemies.Scripts.OnAnimEvent` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Enemies.Scripts.OnHitBullet` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Enemies.Scripts.OnHitFollower` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Enemies.Scripts.OnDamage` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Enemies.Scripts.OnDeath` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Enemies.Scripts.OnFire` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Enemies.Scripts.OnHitObstacle` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Enemies.Scripts.OnTrackLoop` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Enemies.Sounds` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Sounds.Engine` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: LoadSounds reads Engine and Death, both defaulting to empty CResRef and always written |
| `MiniGame.Enemies.Sounds.Death` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: LoadSounds reads Engine and Death, both defaulting to empty CResRef and always written |
| `MiniGame.Enemies.Gun_Banks` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Gun_Banks.BankID` | DWORD | reads it. **Required** | stamps `4294967295` | minigame_deep_dive.md: BankID is read with a default of 0xffffffff if absent, and the build gate checks the resolved value against that same literal |
| `MiniGame.Enemies.Gun_Banks.Gun_Model` | CResRef | reads it. **Required** | not one constant | minigame_deep_dive.md: Gun_Model defaults empty and is gated by resref validity; invalid or absent aborts the whole bank |
| `MiniGame.Enemies.Gun_Banks.Bullet` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Enemies.Gun_Banks.Bullet.Damage` | DWORD | reads it. **Required** | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Enemies.Gun_Banks.Bullet.Lifespan` | FLOAT | reads it. **Required** | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Enemies.Gun_Banks.Bullet.Rate_Of_Fire` | FLOAT | reads it. **Required** | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Enemies.Gun_Banks.Bullet.Speed` | FLOAT | reads it. **Required** | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Enemies.Gun_Banks.Bullet.Target_Type` | DWORD | reads it. **Required** | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Enemies.Gun_Banks.Bullet.Bullet_Model` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: default empty, read unconditionally once Target_Type has succeeded |
| `MiniGame.Enemies.Gun_Banks.Bullet.Collision_Sound` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: default empty, read unconditionally once Target_Type has succeeded |
| `MiniGame.Enemies.Gun_Banks.Fire_Sound` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: Fire_Sound defaults empty and is read unconditionally after the Bullet struct completes |
| `MiniGame.Enemies.Gun_Banks.Sensing_Radius` | FLOAT | reads it | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Enemies.Gun_Banks.Horiz_Spread` | FLOAT | reads it | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Enemies.Gun_Banks.Vert_Spread` | FLOAT | reads it | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Enemies.Gun_Banks.Inaccuracy` | FLOAT | reads it | not one constant | minigame_deep_dive.md: each read reports a presence flag gating whether the next field is attempted, so a genuine absence truncates the chain and the bank is never created |
| `MiniGame.Enemies.Trigger` | BYTE | reads it | stamps `0` | minigame_deep_dive.md: Trigger defaults to 0 when absent and that default is applied unconditionally, the read's presence flag never inspected |
| `MiniGame.Obstacles` | List | reads it | **NOT EXAMINED** |  |
| `MiniGame.Obstacles.Name` | CResRef | reads it | **NOT EXAMINED** |  |
| `MiniGame.Obstacles.Scripts` | Struct | reads it | **NOT EXAMINED** |  |
| `MiniGame.Obstacles.Scripts.OnCreate` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Obstacles.Scripts.OnHeartbeat` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Obstacles.Scripts.OnAnimEvent` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Obstacles.Scripts.OnHitBullet` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `MiniGame.Obstacles.Scripts.OnHitFollower` | CResRef | reads it | stamps `""` | minigame_deep_dive.md: every script field defaults to an empty CResRef and is always written into the script-slot array, so an absent field overwrites with empty rather than leaving a prior value |
| `DisableTransit` | BYTE | never reads it: are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `NoHangBack` | BYTE | never reads it: are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `PlayerOnly` | BYTE | reads it | **NOT EXAMINED** |  |
| `PlayerVsPlayer` | BYTE | never reads it: are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `Grass_Emissive` | DWORD | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtyARGBOne` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtySizeOne` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtyFormulaOne` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtyFuncOne` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtyARGBTwo` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtySizeTwo` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtyFormulaTwo` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtyFuncTwo` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtyARGBThree` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtySizeThree` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtyFormulaThre` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
| `DirtyFuncThree` | INT | never reads it: are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist | not one constant | are.md: nothing reads this, so there is no absent-value for a reader to hold |
