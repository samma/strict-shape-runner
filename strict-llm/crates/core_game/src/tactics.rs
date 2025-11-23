use bevy::prelude::*;
use std::f32::consts::TAU;

/// Tactical actions system for units
pub struct TacticsPlugin;

impl Plugin for TacticsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            (
                apply_tactical_modifiers.before(crate::gameplay::move_units),
                update_tactical_durations,
                calculate_surround_positions,
                calculate_flank_positions,
            ),
        );
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TacticalState {
    pub action: TacticalAction,
    pub start_tick: u64,
    pub target_entity: Option<Entity>,
    pub modifiers: TacticalModifiers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TacticalAction {
    Charge,
    Retreat,
    Surround,
    Hold,
    Flank,
}

#[derive(Clone, Copy, Debug)]
pub struct TacticalModifiers {
    pub attack_mult: f32,
    pub defense_mult: f32,
    pub speed_mult: f32,
}

impl TacticalAction {
    pub fn from_string(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "charge" => Some(TacticalAction::Charge),
            "retreat" => Some(TacticalAction::Retreat),
            "surround" => Some(TacticalAction::Surround),
            "hold" => Some(TacticalAction::Hold),
            "flank" => Some(TacticalAction::Flank),
            _ => None,
        }
    }

    pub fn get_modifiers(&self) -> TacticalModifiers {
        match self {
            TacticalAction::Charge => TacticalModifiers {
                attack_mult: 1.2,
                defense_mult: 0.85,
                speed_mult: 1.5,
            },
            TacticalAction::Retreat => TacticalModifiers {
                attack_mult: 0.8,
                defense_mult: 1.25,
                speed_mult: 1.2,
            },
            TacticalAction::Surround => TacticalModifiers {
                attack_mult: 1.1,
                defense_mult: 1.0,
                speed_mult: 1.0,
            },
            TacticalAction::Hold => TacticalModifiers {
                attack_mult: 1.0,
                defense_mult: 1.3,
                speed_mult: 0.0,
            },
            TacticalAction::Flank => TacticalModifiers {
                attack_mult: 1.25,
                defense_mult: 1.0,
                speed_mult: 1.0,
            },
        }
    }

    pub fn duration_ticks(&self) -> Option<u64> {
        // Duration in ticks (assuming 30 ticks per second)
        match self {
            TacticalAction::Charge => Some(150), // 5 seconds
            TacticalAction::Retreat => Some(90), // 3 seconds
            TacticalAction::Surround => None, // Until cancelled
            TacticalAction::Hold => None, // Until cancelled
            TacticalAction::Flank => Some(300), // 10 seconds
        }
    }
}

impl Default for TacticalModifiers {
    fn default() -> Self {
        Self {
            attack_mult: 1.0,
            defense_mult: 1.0,
            speed_mult: 1.0,
        }
    }
}

/// Apply tactical modifiers to units (deterministic)
fn apply_tactical_modifiers(
    _units: Query<&mut crate::gameplay::Unit>,
    _tactical_states: Query<&TacticalState>,
) {
    // Tactical modifiers are applied in move_units and unit_combat_system
    // This system is a placeholder for future enhancements
}

/// Update tactical durations and expire states (deterministic)
fn update_tactical_durations(
    mut commands: Commands,
    mut units: Query<&mut crate::gameplay::Unit>,
    tactical_states: Query<(Entity, &TacticalState)>,
    time: Res<Time>,
) {
    // Calculate current game tick (deterministic)
    let game_tick = (time.elapsed_secs() * 30.0) as u64;

    for (entity, tactical_state) in tactical_states.iter() {
        if let Some(duration) = tactical_state.action.duration_ticks() {
            if game_tick - tactical_state.start_tick >= duration {
                // Expire tactical state
                commands.entity(entity).remove::<TacticalState>();
            }
        }
    }
}

/// Calculate surround positions (deterministic)
fn calculate_surround_positions(
    mut units: Query<&mut crate::gameplay::Unit>,
    tactical_states: Query<(Entity, &TacticalState)>,
    transforms: Query<&Transform>,
) {
    for (entity, tactical_state) in tactical_states.iter() {
        if tactical_state.action == TacticalAction::Surround {
            if let Some(target_entity) = tactical_state.target_entity {
                if let (Ok(mut unit), Ok(target_transform)) =
                    (units.get_mut(entity), transforms.get(target_entity))
                {
                    // Calculate surround position deterministically
                    let target_pos = target_transform.translation.truncate();
                    let unit_pos = transforms.get(entity).map(|t| t.translation.truncate()).unwrap_or(Vec2::ZERO);
                    
                    // Calculate angle from target to unit
                    let to_unit = unit_pos - target_pos;
                    let angle = to_unit.y.atan2(to_unit.x);
                    let radius = 80.0; // Surround radius
                    
                    // Adjust position to surround target
                    let surround_pos = target_pos + Vec2::from_angle(angle) * radius;
                    unit.rally_target = surround_pos;
                }
            }
        }
    }
}

/// Calculate flank positions (deterministic)
fn calculate_flank_positions(
    mut units: Query<&mut crate::gameplay::Unit>,
    tactical_states: Query<(Entity, &TacticalState)>,
    transforms: Query<&Transform>,
) {
    for (entity, tactical_state) in tactical_states.iter() {
        if tactical_state.action == TacticalAction::Flank {
            if let Some(target_entity) = tactical_state.target_entity {
                if let (Ok(mut unit), Ok(target_transform)) =
                    (units.get_mut(entity), transforms.get(target_entity))
                {
                    // Calculate flank position deterministically
                    let target_pos = target_transform.translation.truncate();
                    let unit_pos = transforms.get(entity).map(|t| t.translation.truncate()).unwrap_or(Vec2::ZERO);
                    
                    // Calculate perpendicular angle for flanking
                    let to_target = target_pos - unit_pos;
                    let base_angle = to_target.y.atan2(to_target.x);
                    let flank_angle = base_angle + TAU / 4.0; // 90 degrees
                    let flank_distance = 100.0;
                    
                    let flank_pos = target_pos + Vec2::from_angle(flank_angle) * flank_distance;
                    unit.rally_target = flank_pos;
                }
            }
        }
    }
}

/// Apply tactical action to units
pub fn apply_tactical_action(
    commands: &mut Commands,
    units: &mut Query<&mut crate::gameplay::Unit>,
    selected_units: &[Entity],
    action: TacticalAction,
    target_entity: Option<Entity>,
    game_tick: u64,
) {
    let modifiers = action.get_modifiers();
    
    for &entity in selected_units {
        if let Ok(mut unit) = units.get_mut(entity) {
            // Apply speed multiplier immediately
            unit.velocity *= modifiers.speed_mult;
        }
        
        // Add tactical state component
        commands.entity(entity).insert(TacticalState {
            action,
            start_tick: game_tick,
            target_entity,
            modifiers,
        });
    }
}

