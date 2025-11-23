use serde::{Deserialize, Serialize};

use crate::types::{FieldDef, TypeDef};

#[derive(Debug, Serialize, Deserialize)]
pub struct FeatureDesignInput {
    pub repo_summary: String,
    pub constraints: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FeatureDesignOutput {
    pub name: String,
    pub rationale: String, // treat Markdown as plain String
    pub components: Vec<Component>,
    pub risks: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    pub responsibility: String,
    pub api: String,
}

// TypeDef for FeatureDesignOutput (for validation of LLM JSON)
pub fn feature_design_output_typedef() -> TypeDef {
    TypeDef::Object(vec![
        FieldDef {
            name: "name",
            ty: TypeDef::Text,
        },
        FieldDef {
            name: "rationale",
            ty: TypeDef::Markdown,
        },
        FieldDef {
            name: "components",
            ty: TypeDef::List(Box::new(TypeDef::Object(vec![
                FieldDef {
                    name: "id",
                    ty: TypeDef::Text,
                },
                FieldDef {
                    name: "responsibility",
                    ty: TypeDef::Text,
                },
                FieldDef {
                    name: "api",
                    ty: TypeDef::Markdown,
                },
            ]))),
        },
        FieldDef {
            name: "risks",
            ty: TypeDef::List(Box::new(TypeDef::Text)),
        },
    ])
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FormationInput {
    pub formation_description: String,
    pub unit_count: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Coordinate {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FormationOutput {
    pub coordinates: Vec<Coordinate>,
}

// TypeDef for FormationOutput (for validation of LLM JSON)
pub fn formation_output_typedef() -> TypeDef {
    TypeDef::Object(vec![
        FieldDef {
            name: "coordinates",
            ty: TypeDef::List(Box::new(TypeDef::Object(vec![
                FieldDef {
                    name: "x",
                    ty: TypeDef::Number,
                },
                FieldDef {
                    name: "y",
                    ty: TypeDef::Number,
                },
            ]))),
        },
    ])
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GameStateSnapshot {
    pub units: Vec<UnitSnapshot>,
    pub enemies: Vec<EnemySnapshot>,
    pub current_formations: Vec<FormationSnapshot>,
    pub board_bounds: (f64, f64),
    pub game_tick: u64,
    pub tactical_opportunities: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UnitSnapshot {
    pub entity_id: u64,
    pub player: usize,
    pub position: (f64, f64),
    pub health: f64,
    pub max_health: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EnemySnapshot {
    pub entity_id: u64,
    pub position: (f64, f64),
    pub health: f64,
    pub threat_level: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FormationSnapshot {
    pub formation_type: String,
    pub unit_ids: Vec<u64>,
    pub center: (f64, f64),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TacticalCommandInput {
    pub command_text: String,
    pub selected_units: Vec<u64>,
    pub game_state: GameStateSnapshot,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TacticalCommandOutput {
    pub formation_type: Option<String>,
    pub target_location: Option<Coordinate>,
    pub target_entity: Option<u64>,
    pub tactical_action: String,
    pub formation_coordinates: Vec<Coordinate>,
    pub confidence: f64,
}

// TypeDef for TacticalCommandOutput (for validation of LLM JSON)
// Note: Option types are handled by allowing null values in JSON, but fields are still required
// The validation will check for field presence, and serde will handle null -> None conversion
pub fn tactical_command_output_typedef() -> TypeDef {
    TypeDef::Object(vec![
        FieldDef {
            name: "formation_type",
            ty: TypeDef::Text, // Option<String> - null is allowed, will be validated separately
        },
        FieldDef {
            name: "target_location",
            ty: TypeDef::Object(vec![
                FieldDef {
                    name: "x",
                    ty: TypeDef::Number,
                },
                FieldDef {
                    name: "y",
                    ty: TypeDef::Number,
                },
            ]), // Option<Coordinate> - null is allowed
        },
        FieldDef {
            name: "target_entity",
            ty: TypeDef::Number, // Option<u64> - null is allowed
        },
        FieldDef {
            name: "tactical_action",
            ty: TypeDef::Text,
        },
        FieldDef {
            name: "formation_coordinates",
            ty: TypeDef::List(Box::new(TypeDef::Object(vec![
                FieldDef {
                    name: "x",
                    ty: TypeDef::Number,
                },
                FieldDef {
                    name: "y",
                    ty: TypeDef::Number,
                },
            ]))),
        },
        FieldDef {
            name: "confidence",
            ty: TypeDef::Number,
        },
    ])
}
