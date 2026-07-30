//! Typed views over the ARE `MiniGame` subsystem.
//!
//! One area in four thousand-odd ships a minigame, and the four that do carry
//! a `MiniGame` struct nested in the ARE root. `Type` selects the mode: 1 is
//! swoop racing, 2 is the turret sequence. Naming anything here for swoop
//! alone names half the subsystem, hence the neutral module name.
//!
//! ## Field layout
//! ```text
//! MiniGame              (Struct -> AreMiniGame)
//! +-- Type / MovementPerSec / LateralAccel / Bump_Plane
//! +-- DoBumping / UseInertia / DOF / Music
//! +-- Far_Clip / Near_Clip / CameraViewAngle
//! +-- Player            (Struct -> AreMiniGamePlayer)
//! |   +-- Models        (List<AreMiniGameModel>)
//! |   `-- Track / Camera / CameraRotate
//! +-- Mouse             (Struct -> AreMiniGameMouse)
//! +-- Enemies           (List<AreMiniGameEnemy>)
//! `-- Obstacles         (List<AreMiniGameObstacle>)
//! ```
//!
//! `Mouse`, `Enemies` and `Obstacles` are siblings of `Player`, not children.
//! This diagram and the reader both nested them under `Player` until a corpus
//! extraction showed otherwise, which meant every enemy and obstacle in the
//! game was silently read as absent: 95 enemies and 67 obstacles across the
//! four minigame areas. `CSWMiniGame::Load` reads the `Enemies` and
//! `Obstacles` lists off the `MiniGame` struct, so those two are
//! engine-attested. `Mouse` sits alongside them in the one vanilla file that
//! carries it, but its loader path is untraced, so that level rests on the
//! data alone.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{FieldSchema, GffType},
    GffStruct, GffValue,
};

use crate::are::AreError;
use crate::gff_helpers::{get_bool, get_f32, get_resref, get_u32, upsert_field};

/// Typed view over the ARE `MiniGame` nested struct.
#[derive(Debug, Clone, PartialEq)]
pub struct AreMiniGame {
    /// Mini-game type (`Type`): 1 = swoop, 2 = turret.
    pub mini_game_type: u32,
    /// Movement speed (`MovementPerSec`).
    pub movement_per_sec: f32,
    /// Lateral acceleration (`LateralAccel`).
    pub lateral_accel: f32,
    /// Bump plane index (`Bump_Plane`).
    pub bump_plane: u32,
    /// Bumping enabled (`DoBumping`).
    pub do_bumping: bool,
    /// Inertia enabled (`UseInertia`).
    pub use_inertia: bool,
    /// Degrees of freedom (`DOF`).
    pub dof: u32,
    /// Music resref (`Music`).
    pub music: ResRef,
    /// Far clip distance (`Far_Clip`).
    pub far_clip: f32,
    /// Near clip distance (`Near_Clip`).
    pub near_clip: f32,
    /// Camera view angle (`CameraViewAngle`).
    pub camera_view_angle: f32,
    /// Player sub-struct (`Player`).
    pub player: Option<AreMiniGamePlayer>,
    /// Mouse axis settings (`Mouse`), when the area carries the struct.
    ///
    /// A sibling of `Player`, not a child of it. One vanilla minigame area of
    /// four has it.
    ///
    /// [`Option`] rather than a defaulted value, because presence and default
    /// are different questions for a struct. A default answers what the
    /// engine substitutes for an absent scalar; it says nothing about whether
    /// a nested struct exists. Materialising an all-zero `Mouse` for the
    /// three files without one and then writing it back would invent
    /// structure those files never had. `MiniGame` itself is an `Option` on
    /// [`Are`] for the same reason, so this matches the convention already in
    /// place rather than adding a second one.
    ///
    /// What the engine does with an absent `Mouse` is untraced, which is the
    /// argument for `Option` rather than against it: preserving the file's
    /// actual state invents nothing under that ignorance.
    pub mouse: Option<AreMiniGameMouse>,
    /// Enemy list (`Enemies`), a sibling of `Player`.
    pub enemies: Vec<AreMiniGameEnemy>,
    /// Obstacle list (`Obstacles`), a sibling of `Player`.
    pub obstacles: Vec<AreMiniGameObstacle>,
}

impl Default for AreMiniGame {
    fn default() -> Self {
        Self {
            mini_game_type: 0,
            movement_per_sec: 0.0,
            lateral_accel: 60.0,
            bump_plane: 0,
            do_bumping: false,
            use_inertia: false,
            dof: 0,
            music: ResRef::blank(),
            far_clip: 100.0,
            near_clip: 0.1,
            camera_view_angle: 65.0,
            player: None,
            mouse: None,
            enemies: Vec::new(),
            obstacles: Vec::new(),
        }
    }
}

impl AreMiniGame {
    pub(crate) fn from_struct(structure: &GffStruct) -> Result<Self, AreError> {
        let player = match structure.field("Player") {
            Some(GffValue::Struct(s)) => Some(AreMiniGamePlayer::from_struct(s)?),
            Some(_) => {
                return Err(AreError::TypeMismatch {
                    field: "MiniGame.Player",
                    expected: "Struct",
                });
            }
            None => None,
        };

        // Siblings of `Player`, not children. `CSWMiniGame::Load` reads the
        // `Enemies` and `Obstacles` lists off this struct, and every vanilla
        // minigame area puts them here. `Mouse` sits alongside them in the
        // one file that has it; its loader path is untraced, so the level is
        // data-attested rather than engine-attested.
        let mouse = match structure.field("Mouse") {
            Some(GffValue::Struct(s)) => Some(AreMiniGameMouse::from_struct(s)),
            Some(_) => {
                return Err(AreError::TypeMismatch {
                    field: "MiniGame.Mouse",
                    expected: "Struct",
                });
            }
            None => None,
        };

        let enemies = match structure.field("Enemies") {
            Some(GffValue::List(items)) => items
                .iter()
                .map(AreMiniGameEnemy::from_struct)
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => {
                return Err(AreError::TypeMismatch {
                    field: "MiniGame.Enemies",
                    expected: "List",
                });
            }
            None => Vec::new(),
        };

        let obstacles = match structure.field("Obstacles") {
            Some(GffValue::List(items)) => items
                .iter()
                .map(AreMiniGameObstacle::from_struct)
                .collect::<Vec<_>>(),
            Some(_) => {
                return Err(AreError::TypeMismatch {
                    field: "MiniGame.Obstacles",
                    expected: "List",
                });
            }
            None => Vec::new(),
        };

        Ok(Self {
            mini_game_type: get_u32(structure, "Type").unwrap_or(0),
            movement_per_sec: get_f32(structure, "MovementPerSec").unwrap_or(0.0),
            lateral_accel: get_f32(structure, "LateralAccel").unwrap_or(60.0),
            bump_plane: get_u32(structure, "Bump_Plane").unwrap_or(0),
            do_bumping: get_bool(structure, "DoBumping").unwrap_or(false),
            use_inertia: get_bool(structure, "UseInertia").unwrap_or(false),
            dof: get_u32(structure, "DOF").unwrap_or(0),
            music: get_resref(structure, "Music").unwrap_or_default(),
            far_clip: get_f32(structure, "Far_Clip").unwrap_or(100.0),
            near_clip: get_f32(structure, "Near_Clip").unwrap_or(0.1),
            camera_view_angle: get_f32(structure, "CameraViewAngle").unwrap_or(65.0),
            player,
            mouse,
            enemies,
            obstacles,
        })
    }

    pub(crate) fn to_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(&mut s, "Type", GffValue::UInt32(self.mini_game_type));
        upsert_field(
            &mut s,
            "MovementPerSec",
            GffValue::Single(self.movement_per_sec),
        );
        upsert_field(&mut s, "LateralAccel", GffValue::Single(self.lateral_accel));
        upsert_field(&mut s, "Bump_Plane", GffValue::UInt32(self.bump_plane));
        upsert_field(
            &mut s,
            "DoBumping",
            GffValue::UInt8(u8::from(self.do_bumping)),
        );
        upsert_field(
            &mut s,
            "UseInertia",
            GffValue::UInt8(u8::from(self.use_inertia)),
        );
        upsert_field(&mut s, "DOF", GffValue::UInt32(self.dof));
        upsert_field(&mut s, "Music", GffValue::ResRef(self.music));
        upsert_field(&mut s, "Far_Clip", GffValue::Single(self.far_clip));
        upsert_field(&mut s, "Near_Clip", GffValue::Single(self.near_clip));
        upsert_field(
            &mut s,
            "CameraViewAngle",
            GffValue::Single(self.camera_view_angle),
        );
        if let Some(player) = &self.player {
            upsert_field(
                &mut s,
                "Player",
                GffValue::Struct(Box::new(player.to_struct())),
            );
        }
        if let Some(mouse) = &self.mouse {
            upsert_field(
                &mut s,
                "Mouse",
                GffValue::Struct(Box::new(mouse.to_struct())),
            );
        }
        let enemy_structs: Vec<GffStruct> = self
            .enemies
            .iter()
            .map(AreMiniGameEnemy::to_struct)
            .collect();
        upsert_field(&mut s, "Enemies", GffValue::List(enemy_structs));
        let obstacle_structs: Vec<GffStruct> = self
            .obstacles
            .iter()
            .map(AreMiniGameObstacle::to_struct)
            .collect();
        upsert_field(&mut s, "Obstacles", GffValue::List(obstacle_structs));
        s
    }
}

/// Typed view over the `MiniGame.Player` sub-struct.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AreMiniGamePlayer {
    /// Player model list (`Models`).
    pub models: Vec<AreMiniGameModel>,
    /// Track resref (`Track`).
    pub track: ResRef,
    /// Camera resref (`Camera`) - only used for turret type (type 2).
    pub camera: ResRef,
    /// Camera rotation flag (`CameraRotate`).
    pub camera_rotate: bool,
}

impl AreMiniGamePlayer {
    fn from_struct(structure: &GffStruct) -> Result<Self, AreError> {
        let models = match structure.field("Models") {
            Some(GffValue::List(items)) => items
                .iter()
                .map(AreMiniGameModel::from_struct)
                .collect::<Vec<_>>(),
            Some(_) => {
                return Err(AreError::TypeMismatch {
                    field: "MiniGame.Player.Models",
                    expected: "List",
                });
            }
            None => Vec::new(),
        };

        Ok(Self {
            models,
            track: get_resref(structure, "Track").unwrap_or_default(),
            camera: get_resref(structure, "Camera").unwrap_or_default(),
            camera_rotate: get_bool(structure, "CameraRotate").unwrap_or(false),
        })
    }

    fn to_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        let model_structs: Vec<GffStruct> = self
            .models
            .iter()
            .map(AreMiniGameModel::to_struct)
            .collect();
        upsert_field(&mut s, "Models", GffValue::List(model_structs));
        upsert_field(&mut s, "Track", GffValue::ResRef(self.track));
        upsert_field(&mut s, "Camera", GffValue::ResRef(self.camera));
        upsert_field(
            &mut s,
            "CameraRotate",
            GffValue::UInt8(u8::from(self.camera_rotate)),
        );
        s
    }
}

/// Typed view over one model entry in a mini-game model list.
#[derive(Debug, Clone, PartialEq)]
pub struct AreMiniGameModel {
    /// Model resref (`Model`).
    pub model: ResRef,
    /// Whether the model rotates (`RotatingModel`).
    pub rotating_model: bool,
}

impl Default for AreMiniGameModel {
    fn default() -> Self {
        Self {
            model: ResRef::blank(),
            rotating_model: true,
        }
    }
}

impl AreMiniGameModel {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            model: get_resref(structure, "Model").unwrap_or_default(),
            rotating_model: get_bool(structure, "RotatingModel").unwrap_or(true),
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(&mut s, "Model", GffValue::ResRef(self.model));
        upsert_field(
            &mut s,
            "RotatingModel",
            GffValue::UInt8(u8::from(self.rotating_model)),
        );
        s
    }
}

/// Typed view over the `MiniGame.Player.Mouse` sub-struct.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AreMiniGameMouse {
    /// X axis index (`AxisX`).
    pub axis_x: u32,
    /// Y axis index (`AxisY`).
    pub axis_y: u32,
    /// Flip X axis (`FlipAxisX`).
    pub flip_axis_x: bool,
    /// Flip Y axis (`FlipAxisY`).
    pub flip_axis_y: bool,
}

impl AreMiniGameMouse {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            axis_x: get_u32(structure, "AxisX").unwrap_or(0),
            axis_y: get_u32(structure, "AxisY").unwrap_or(0),
            flip_axis_x: get_bool(structure, "FlipAxisX").unwrap_or(false),
            flip_axis_y: get_bool(structure, "FlipAxisY").unwrap_or(false),
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(&mut s, "AxisX", GffValue::UInt32(self.axis_x));
        upsert_field(&mut s, "AxisY", GffValue::UInt32(self.axis_y));
        upsert_field(
            &mut s,
            "FlipAxisX",
            GffValue::UInt8(u8::from(self.flip_axis_x)),
        );
        upsert_field(
            &mut s,
            "FlipAxisY",
            GffValue::UInt8(u8::from(self.flip_axis_y)),
        );
        s
    }
}

/// Typed view over one enemy entry in `MiniGame.Player.Enemies`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AreMiniGameEnemy {
    /// Enemy model list (`Models`).
    pub models: Vec<AreMiniGameModel>,
    /// Enemy track resref (`Track`).
    pub track: ResRef,
}

impl AreMiniGameEnemy {
    fn from_struct(structure: &GffStruct) -> Result<Self, AreError> {
        let models = match structure.field("Models") {
            Some(GffValue::List(items)) => items
                .iter()
                .map(AreMiniGameModel::from_struct)
                .collect::<Vec<_>>(),
            Some(_) => {
                return Err(AreError::TypeMismatch {
                    field: "MiniGame.Player.Enemies[].Models",
                    expected: "List",
                });
            }
            None => Vec::new(),
        };

        Ok(Self {
            models,
            track: get_resref(structure, "Track").unwrap_or_default(),
        })
    }

    fn to_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        let model_structs: Vec<GffStruct> = self
            .models
            .iter()
            .map(AreMiniGameModel::to_struct)
            .collect();
        upsert_field(&mut s, "Models", GffValue::List(model_structs));
        upsert_field(&mut s, "Track", GffValue::ResRef(self.track));
        s
    }
}

/// Typed view over one obstacle entry in `MiniGame.Player.Obstacles`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AreMiniGameObstacle {
    /// Obstacle name resref (`Name`).
    pub name: ResRef,
}

impl AreMiniGameObstacle {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            name: get_resref(structure, "Name").unwrap_or_default(),
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(&mut s, "Name", GffValue::ResRef(self.name));
        s
    }
}

/// ARE `MiniGame` struct child schema.
pub(crate) static MINI_GAME_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Type",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MovementPerSec",
        expected_type: GffType::Single,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LateralAccel",
        expected_type: GffType::Single,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Bump_Plane",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "DoBumping",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "UseInertia",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "DOF",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Music",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Far_Clip",
        expected_type: GffType::Single,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Near_Clip",
        expected_type: GffType::Single,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "CameraViewAngle",
        expected_type: GffType::Single,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Player",
        expected_type: GffType::Struct,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Mouse",
        expected_type: GffType::Struct,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Enemies",
        expected_type: GffType::List,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Obstacles",
        expected_type: GffType::List,
        required: false,
        children: None,
        constraint: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    use crate::are::{read_are_from_bytes, write_are_to_vec, Are};
    use rakata_formats::Gff;

    /// Asserts every label the writer emits is declared in the schema at the
    /// level it lands on.
    ///
    /// Recursion only happens where a schema entry declares `children`, so a
    /// level with `children: None` is skipped rather than failed. That keeps
    /// the guard honest while the subsystem's child schemas are still being
    /// filled in: it covers exactly the levels that claim to be covered.
    fn assert_declared(structure: &GffStruct, schema: &[FieldSchema], path: &str) {
        for field in &structure.fields {
            let entry = schema
                .iter()
                .find(|f| f.label == field.label.as_str())
                .unwrap_or_else(|| {
                    panic!("{path}.{} is written but not in the schema", field.label)
                });
            let child_path = format!("{path}.{}", field.label);
            match (&field.value, entry.children) {
                (GffValue::Struct(inner), Some(children)) => {
                    assert_declared(inner, children, &child_path);
                }
                (GffValue::List(items), Some(children)) => {
                    for item in items {
                        assert_declared(item, children, &child_path);
                    }
                }
                _ => {}
            }
        }
    }

    #[test]
    fn every_written_minigame_label_is_in_the_schema() {
        // Populated rather than default, so the fields the writer only emits
        // when present are actually emitted.
        let mini_game = AreMiniGame {
            player: Some(AreMiniGamePlayer::default()),
            mouse: Some(AreMiniGameMouse::default()),
            enemies: vec![AreMiniGameEnemy::default()],
            obstacles: vec![AreMiniGameObstacle::default()],
            ..AreMiniGame::default()
        };
        assert_declared(&mini_game.to_struct(), MINI_GAME_CHILDREN, "MiniGame");
    }

    #[test]
    fn type_mismatch_on_mini_game_field_is_error() {
        let mut root = GffStruct::new(-1);
        root.push_field("MiniGame", GffValue::UInt32(7));
        let gff = Gff::new(*b"ARE ", root);
        let err = Are::from_gff(&gff).expect_err("must fail");
        assert!(matches!(
            err,
            AreError::TypeMismatch {
                field: "MiniGame",
                expected: "Struct"
            }
        ));
    }

    #[test]
    fn mini_game_struct_roundtrips() {
        let mg = AreMiniGame {
            mini_game_type: 1,
            movement_per_sec: 25.0,
            lateral_accel: 45.0,
            bump_plane: 2,
            do_bumping: true,
            use_inertia: true,
            dof: 3,
            music: ResRef::new("mus_swoop").expect("valid test resref"),
            far_clip: 200.0,
            near_clip: 0.5,
            camera_view_angle: 70.0,
            player: Some(AreMiniGamePlayer {
                models: vec![AreMiniGameModel {
                    model: ResRef::new("swoopbike").expect("valid test resref"),
                    rotating_model: false,
                }],
                track: ResRef::new("trk_race01").expect("valid test resref"),
                camera: ResRef::new("cam_swoop").expect("valid test resref"),
                camera_rotate: true,
            }),
            // Siblings of `Player`, matching where the files put them.
            mouse: Some(AreMiniGameMouse {
                axis_x: 1,
                axis_y: 2,
                flip_axis_x: true,
                flip_axis_y: false,
            }),
            enemies: vec![AreMiniGameEnemy {
                models: Vec::new(),
                track: ResRef::new("trk_enemy01").expect("valid test resref"),
            }],
            obstacles: vec![AreMiniGameObstacle {
                name: ResRef::new("obs_rock").expect("valid test resref"),
            }],
        };

        let mut are = Are::new();
        are.mini_game = Some(mg);

        let encoded = write_are_to_vec(&are).expect("encode");
        let reparsed = read_are_from_bytes(&encoded).expect("decode");

        let mg_out = reparsed.mini_game.expect("MiniGame must survive roundtrip");
        assert_eq!(mg_out.mini_game_type, 1);
        assert!((mg_out.movement_per_sec - 25.0).abs() < f32::EPSILON);
        assert!((mg_out.lateral_accel - 45.0).abs() < f32::EPSILON);
        assert_eq!(mg_out.bump_plane, 2);
        assert!(mg_out.do_bumping);
        assert!(mg_out.use_inertia);
        assert_eq!(mg_out.dof, 3);
        assert_eq!(mg_out.music, "mus_swoop");
        assert!((mg_out.far_clip - 200.0).abs() < f32::EPSILON);
        assert!((mg_out.near_clip - 0.5).abs() < f32::EPSILON);
        assert!((mg_out.camera_view_angle - 70.0).abs() < f32::EPSILON);

        let player = mg_out.player.expect("Player must survive roundtrip");
        assert_eq!(player.models.len(), 1);
        assert_eq!(player.models[0].model, "swoopbike");
        assert!(!player.models[0].rotating_model);
        assert_eq!(player.track, "trk_race01");
        assert_eq!(player.camera, "cam_swoop");
        assert!(player.camera_rotate);
        let mouse = mg_out.mouse.as_ref().expect("Mouse must survive roundtrip");
        assert_eq!(mouse.axis_x, 1);
        assert_eq!(mouse.axis_y, 2);
        assert!(mouse.flip_axis_x);
        assert!(!mouse.flip_axis_y);
        assert_eq!(mg_out.enemies.len(), 1);
        assert!(mg_out.enemies[0].models.is_empty());
        assert_eq!(mg_out.enemies[0].track, "trk_enemy01");
        assert_eq!(mg_out.obstacles.len(), 1);
        assert_eq!(mg_out.obstacles[0].name, "obs_rock");

        // Pin the level, not just the round-trip. The reader looked these up
        // on `Player` for as long as the type existed, which read every
        // vanilla minigame as having no enemies and no obstacles at all. A
        // round-trip could not catch it: nothing was read, so nothing was
        // written, and the two agreed.
        let encoded_gff = are.to_gff();
        let Some(GffValue::Struct(mini_game)) = encoded_gff.root.field("MiniGame") else {
            panic!("MiniGame must be a struct");
        };
        for label in ["Mouse", "Enemies", "Obstacles"] {
            assert!(
                mini_game.field(label).is_some(),
                "{label} belongs on MiniGame"
            );
        }
        let Some(GffValue::Struct(player_struct)) = mini_game.field("Player") else {
            panic!("Player must be a struct");
        };
        for label in ["Mouse", "Enemies", "Obstacles"] {
            assert!(
                player_struct.field(label).is_none(),
                "{label} must not be written under Player"
            );
        }
    }

    #[test]
    fn an_area_without_a_mouse_struct_does_not_gain_one() {
        // Three of the four vanilla minigame areas carry no `Mouse`. Writing
        // an all-zero one back would invent structure they never had, which a
        // defaulted field rather than an `Option` would do silently.
        let mut are = Are::new();
        are.mini_game = Some(AreMiniGame {
            mouse: None,
            ..AreMiniGame::default()
        });

        let encoded = are.to_gff();
        let Some(GffValue::Struct(mini_game)) = encoded.root.field("MiniGame") else {
            panic!("MiniGame must be a struct");
        };
        assert!(mini_game.field("Mouse").is_none());

        let reparsed = Are::from_gff(&encoded).expect("parses");
        assert!(reparsed.mini_game.expect("minigame").mouse.is_none());
    }
}
