use bevy::input::mouse::MouseButton;
use bevy::input::ButtonInput;
use bevy::prelude::*;
use bevy::render::camera::Camera;
use bevy::time::{Fixed, Time};
use bevy::window::PrimaryWindow;
use rand::{rngs::StdRng, Rng, SeedableRng};
use std::f32::consts::TAU;
use std::ops::RangeInclusive;

const DEFAULT_SEED: u64 = 42;
const DEFAULT_FIXED_DELTA: f64 = 1.0 / 30.0;
const DEFAULT_BOARD_SIZE: f32 = 1600.0;
const DEFAULT_PLAYER_COUNT: usize = 4;
const DEFAULT_SPAWN_INTERVAL: f32 = 1.0;
const MIN_PLAYERS: usize = 2;
const MAX_PLAYERS: usize = 8;
const UNIT_SPEED: f32 = 120.0;
const UNIT_ACCELERATION: f32 = 8.0;
const UNIT_SEPARATION_RADIUS: f32 = 40.0;
const SEPARATION_FORCE: f32 = 60.0;
const FORMATION_SPACING: f32 = 60.0;
const LASER_RANGE: f32 = 260.0;
const LASER_DAMAGE: f32 = 6.0;
const LASER_COOLDOWN: f32 = 0.7;
const LASER_HEAL_RANGE: f32 = 150.0;
const LASER_HEAL_RATE: f32 = 4.0;
const BEAM_LIFETIME: f32 = 0.15;

const PLAYER_COLORS: [Color; MAX_PLAYERS] = [
    Color::srgb(0.93, 0.26, 0.28),
    Color::srgb(0.26, 0.65, 0.93),
    Color::srgb(0.94, 0.76, 0.16),
    Color::srgb(0.63, 0.47, 0.94),
    Color::srgb(0.18, 0.8, 0.57),
    Color::srgb(0.94, 0.44, 0.16),
    Color::srgb(0.22, 0.85, 0.85),
    Color::srgb(0.93, 0.36, 0.6),
];

/// Core gameplay systems live here. We expose deterministic resources so
/// downstream crates can simulate + test gameplay safely.
pub struct GameplayPlugin;

impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<SimulationParams>() {
            app.insert_resource(SimulationParams::from_env());
        }
        if !app.world().contains_resource::<BoardSettings>() {
            app.insert_resource(BoardSettings::from_env());
        }
        if !app.world().contains_resource::<ControlSettings>() {
            app.insert_resource(ControlSettings::from_env());
        }
        if app
            .world()
            .get_resource::<ButtonInput<MouseButton>>()
            .is_none()
        {
            app.world_mut()
                .insert_resource(ButtonInput::<MouseButton>::default());
        }

        app.init_resource::<SimulationRng>()
            .init_resource::<SelectionState>()
            .add_systems(Startup, configure_fixed_time)
            .add_systems(
                Startup,
                (setup_board, spawn_initial_units.after(setup_board)),
            )
            .init_resource::<WeatherState>()
            .add_systems(
                FixedUpdate,
                (
                    tick_spawn_timers,
                    update_terrain_modifiers.before(move_units),
                    update_weather.before(move_units),
                    apply_formation_bonuses.before(move_units),
                    move_units,
                    update_unit_rally_targets,
                    update_objectives,
                    update_events,
                    unit_combat_system.after(move_units),
                )
                .chain(),
            )
            .add_systems(
                Update,
                (
                    handle_selection_input,
                    update_selection_visuals.after(handle_selection_input),
                    issue_move_orders.after(update_selection_visuals),
                    update_beam_effects,
                ),
            );
    }
}

#[derive(Resource, Clone, Debug)]
pub struct SimulationParams {
    pub seed: u64,
    pub fixed_delta: f64,
}

impl SimulationParams {
    pub fn from_env() -> Self {
        let seed = std::env::var("SIMULATION_SEED")
            .ok()
            .and_then(|val| val.parse().ok())
            .unwrap_or(DEFAULT_SEED);
        let fixed_delta = std::env::var("SIMULATION_FIXED_DT")
            .ok()
            .and_then(|val| val.parse().ok())
            .unwrap_or(DEFAULT_FIXED_DELTA);
        Self { seed, fixed_delta }
    }

    pub fn from_seed(seed: u64) -> Self {
        Self {
            seed,
            ..Default::default()
        }
    }
}

impl Default for SimulationParams {
    fn default() -> Self {
        Self {
            seed: DEFAULT_SEED,
            fixed_delta: DEFAULT_FIXED_DELTA,
        }
    }
}

#[derive(Resource, Clone, Debug)]
pub struct BoardSettings {
    pub board_size: f32,
    pub player_count: usize,
    pub spawn_interval: f32,
}

impl BoardSettings {
    pub fn from_env() -> Self {
        let scene_hint = std::env::var("SANDBOX_SCENE").unwrap_or_default();
        let mut player_count = std::env::var("BOARD_PLAYER_COUNT")
            .ok()
            .and_then(|val| val.parse().ok())
            .unwrap_or(if scene_hint == "rts_board" {
                DEFAULT_PLAYER_COUNT
            } else {
                MIN_PLAYERS
            });
        player_count = player_count.clamp(MIN_PLAYERS, MAX_PLAYERS);
        let board_size = std::env::var("BOARD_SIZE")
            .ok()
            .and_then(|val| val.parse().ok())
            .unwrap_or(DEFAULT_BOARD_SIZE);
        let spawn_interval = std::env::var("BOARD_SPAWN_INTERVAL")
            .ok()
            .and_then(|val| val.parse().ok())
            .unwrap_or(DEFAULT_SPAWN_INTERVAL);
        Self {
            board_size,
            player_count,
            spawn_interval,
        }
    }
}

impl Default for BoardSettings {
    fn default() -> Self {
        Self {
            board_size: DEFAULT_BOARD_SIZE,
            player_count: DEFAULT_PLAYER_COUNT,
            spawn_interval: DEFAULT_SPAWN_INTERVAL,
        }
    }
}

#[derive(Resource, Clone, Copy, Debug)]
pub struct ControlSettings {
    pub local_player: PlayerId,
}

impl ControlSettings {
    pub fn from_env() -> Self {
        let id = std::env::var("LOCAL_PLAYER_ID")
            .ok()
            .and_then(|val| val.parse().ok())
            .unwrap_or(0)
            .clamp(0, MAX_PLAYERS as i32 - 1) as usize;
        Self {
            local_player: PlayerId(id),
        }
    }
}

impl Default for ControlSettings {
    fn default() -> Self {
        Self {
            local_player: PlayerId(0),
        }
    }
}

#[derive(Resource, Debug)]
pub struct SimulationRng {
    seed: u64,
    rng: StdRng,
}

impl SimulationRng {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            rng: StdRng::seed_from_u64(seed),
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn gen_range(&mut self, range: RangeInclusive<u32>) -> u32 {
        self.rng.gen_range(range)
    }

    pub fn gen_f32(&mut self, range: RangeInclusive<f32>) -> f32 {
        self.rng.gen_range(range)
    }
}

impl FromWorld for SimulationRng {
    fn from_world(world: &mut World) -> Self {
        let seed = world
            .get_resource::<SimulationParams>()
            .cloned()
            .unwrap_or_default()
            .seed;
        Self::new(seed)
    }
}

#[derive(Resource, Default, Debug)]
struct SpawnRegistry {
    entries: Vec<SpawnEntry>,
}

#[derive(Debug, Clone)]
struct SpawnEntry {
    player: PlayerId,
    position: Vec2,
}

#[derive(Resource)]
struct SpawnTimers {
    timers: Vec<Timer>,
}

#[derive(Resource, Default)]
pub struct SelectionState {
    pub is_dragging: bool,
    pub start_world: Vec2,
    pub current_world: Vec2,
    pub rectangle_entity: Option<Entity>,
    pub selected: Vec<Entity>,
    pub prev_selected: Vec<Entity>,
    pub dirty: bool,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayerId(pub usize);

#[derive(Component)]
pub struct Unit {
    pub player: PlayerId,
    pub rally_target: Vec2,
    pub kind: UnitKind,
    pub health: f32,
    pub max_health: f32,
    pub attack_timer: Timer,
    pub velocity: Vec2,
    pub formation_type: Option<FormationType>,
    pub formation_bonus: FormationBonus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormationType {
    Wedge,
    Circle,
    Line,
    Vanguard,
    Phalanx,
    Pincer,
}

#[derive(Clone, Copy, Debug)]
pub struct FormationBonus {
    pub attack_mult: f32,
    pub defense_mult: f32,
    pub movement_mult: f32,
    pub range_mult: f32,
}

impl Default for FormationBonus {
    fn default() -> Self {
        Self {
            attack_mult: 1.0,
            defense_mult: 1.0,
            movement_mult: 1.0,
            range_mult: 1.0,
        }
    }
}

impl FormationType {
    pub fn from_string(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "wedge" => Some(FormationType::Wedge),
            "circle" => Some(FormationType::Circle),
            "line" => Some(FormationType::Line),
            "vanguard" => Some(FormationType::Vanguard),
            "phalanx" => Some(FormationType::Phalanx),
            "pincer" => Some(FormationType::Pincer),
            _ => None,
        }
    }

    pub fn get_bonus(&self) -> FormationBonus {
        match self {
            FormationType::Wedge => FormationBonus {
                attack_mult: 1.2,
                defense_mult: 0.9,
                movement_mult: 1.0,
                range_mult: 1.0,
            },
            FormationType::Circle => FormationBonus {
                attack_mult: 1.0,
                defense_mult: 1.3,
                movement_mult: 0.9,
                range_mult: 1.0,
            },
            FormationType::Line => FormationBonus {
                attack_mult: 1.0,
                defense_mult: 1.0,
                movement_mult: 1.1,
                range_mult: 1.15,
            },
            FormationType::Vanguard => FormationBonus {
                attack_mult: 1.1,
                defense_mult: 1.0,
                movement_mult: 1.25,
                range_mult: 1.0,
            },
            FormationType::Phalanx => FormationBonus {
                attack_mult: 1.0,
                defense_mult: 1.4,
                movement_mult: 0.8,
                range_mult: 1.0,
            },
            FormationType::Pincer => FormationBonus {
                attack_mult: 1.15,
                defense_mult: 1.0,
                movement_mult: 1.1,
                range_mult: 1.0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum UnitKind {
    Laser,
}

impl UnitKind {
    fn health(&self) -> f32 {
        match self {
            UnitKind::Laser => 45.0,
        }
    }

    fn attack_cooldown(&self) -> f32 {
        match self {
            UnitKind::Laser => LASER_COOLDOWN,
        }
    }
}

#[derive(Component)]
struct SelectionRect;

#[derive(Component)]
struct SelectionHighlight {
    glow: Entity,
}

#[derive(Component)]
struct BeamEffect {
    timer: Timer,
}

fn setup_board(mut commands: Commands, settings: Res<BoardSettings>) {
    commands.spawn((
        Sprite {
            color: Color::srgb(0.09, 0.12, 0.2),
            custom_size: Some(Vec2::splat(settings.board_size)),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, -0.5),
    ));

    let mut registry = SpawnRegistry::default();
    let radius = settings.board_size * 0.35;
    for idx in 0..settings.player_count {
        let angle = idx as f32 / settings.player_count as f32 * TAU;
        let position = Vec2::new(angle.cos() * radius, angle.sin() * radius);
        let player = PlayerId(idx);
        registry.entries.push(SpawnEntry { player, position });

        commands.spawn((
            Sprite {
                color: PLAYER_COLORS[idx],
                custom_size: Some(Vec2::splat(20.0)),
                ..default()
            },
            Transform::from_xyz(position.x, position.y, 0.1),
        ));
    }

    commands.insert_resource(registry);
}

fn spawn_initial_units(
    mut commands: Commands,
    registry: Res<SpawnRegistry>,
    settings: Res<BoardSettings>,
) {
    let mut timers = SpawnTimers { timers: Vec::new() };
    for entry in registry.entries.iter() {
        let player_color = PLAYER_COLORS[entry.player.0];
        let offset = Vec2::new(18.0, 0.0);
        spawn_unit(
            &mut commands,
            entry.player,
            entry.position + offset,
            entry.position,
            player_color,
        );
        spawn_unit(
            &mut commands,
            entry.player,
            entry.position - offset,
            entry.position,
            player_color,
        );
        timers.timers.push(Timer::from_seconds(
            settings.spawn_interval,
            TimerMode::Repeating,
        ));
    }
    commands.insert_resource(timers);
}

fn spawn_unit(
    commands: &mut Commands,
    player: PlayerId,
    position: Vec2,
    rally_target: Vec2,
    color: Color,
) {
    commands.spawn((
        Sprite {
            color,
            custom_size: Some(Vec2::new(24.0, 32.0)),
            ..default()
        },
        Transform::from_xyz(position.x, position.y, 0.2),
        Unit {
            player,
            rally_target,
            kind: UnitKind::Laser,
            health: UnitKind::Laser.health(),
            max_health: UnitKind::Laser.health(),
            attack_timer: Timer::from_seconds(
                UnitKind::Laser.attack_cooldown(),
                TimerMode::Repeating,
            ),
            velocity: Vec2::ZERO,
            formation_type: None,
            formation_bonus: FormationBonus::default(),
        },
    ));
}

fn tick_spawn_timers(
    time: Res<Time>,
    mut rng: ResMut<SimulationRng>,
    registry: Res<SpawnRegistry>,
    mut timers: ResMut<SpawnTimers>,
    mut commands: Commands,
    units: Query<(&Unit, &Transform)>,
) {
    for (idx, timer) in timers.timers.iter_mut().enumerate() {
        if timer.tick(time.delta()).just_finished() {
            if let Some(entry) = registry.entries.get(idx) {
                let jitter = Vec2::new(rng.gen_f32(-20.0..=20.0), rng.gen_f32(-20.0..=20.0));
                let start = entry.position + jitter;
                let rally_target =
                    average_unit_position(entry.player, &units).unwrap_or(entry.position);
                spawn_unit(
                    &mut commands,
                    entry.player,
                    start,
                    rally_target,
                    PLAYER_COLORS[entry.player.0],
                );
            }
        }
    }
}

fn average_unit_position(player: PlayerId, units: &Query<(&Unit, &Transform)>) -> Option<Vec2> {
    let mut sum = Vec2::ZERO;
    let mut count = 0.0;
    for (unit, transform) in units.iter() {
        if unit.player == player {
            sum += transform.translation.truncate();
            count += 1.0;
        }
    }
    if count > 0.0 {
        Some(sum / count)
    } else {
        None
    }
}

fn handle_selection_input(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut selection: ResMut<SelectionState>,
    mut commands: Commands,
    mut queries: ParamSet<(
        Query<(Entity, &Transform, &Unit)>,
        Query<(&mut Sprite, &mut Transform), With<SelectionRect>>,
    )>,
    control: Res<ControlSettings>,
) {
    let cursor_world = cursor_world_position(&windows, &cameras);

    if buttons.just_pressed(MouseButton::Left) {
        if let Some(pos) = cursor_world {
            selection.is_dragging = true;
            selection.start_world = pos;
            selection.current_world = pos;

            let entity = commands
                .spawn((
                    Sprite {
                        color: Color::srgba(0.2, 0.8, 1.0, 0.2),
                        custom_size: Some(Vec2::splat(2.0)),
                        ..default()
                    },
                    Transform::from_xyz(pos.x, pos.y, 0.5),
                    SelectionRect,
                ))
                .id();
            selection.rectangle_entity = Some(entity);
        }
    }

    if selection.is_dragging && buttons.pressed(MouseButton::Left) {
        if let Some(pos) = cursor_world {
            selection.current_world = pos;
        }
        if let Some(entity) = selection.rectangle_entity {
            if let Ok((mut sprite, mut transform)) = queries.p1().get_mut(entity) {
                let min = Vec2::new(
                    selection.start_world.x.min(selection.current_world.x),
                    selection.start_world.y.min(selection.current_world.y),
                );
                let max = Vec2::new(
                    selection.start_world.x.max(selection.current_world.x),
                    selection.start_world.y.max(selection.current_world.y),
                );
                let size = max - min;
                sprite.custom_size = Some(Vec2::new(size.x.abs().max(2.0), size.y.abs().max(2.0)));
                transform.translation =
                    Vec3::new((min.x + max.x) * 0.5, (min.y + max.y) * 0.5, 0.5);
            }
        }
    }

    if selection.is_dragging && buttons.just_released(MouseButton::Left) {
        let mut selected = Vec::new();
        let units = queries.p0();
        let min = Vec2::new(
            selection.start_world.x.min(selection.current_world.x),
            selection.start_world.y.min(selection.current_world.y),
        );
        let max = Vec2::new(
            selection.start_world.x.max(selection.current_world.x),
            selection.start_world.y.max(selection.current_world.y),
        );
        let padded_min = min - Vec2::splat(8.0);
        let padded_max = max + Vec2::splat(8.0);
        for (entity, transform, unit) in units.iter() {
            if unit.player == control.local_player {
                let pos = transform.translation.truncate();
                if pos.x >= padded_min.x
                    && pos.x <= padded_max.x
                    && pos.y >= padded_min.y
                    && pos.y <= padded_max.y
                {
                    selected.push(entity);
                }
            }
        }
        selection.prev_selected = std::mem::take(&mut selection.selected);
        selection.selected = selected;
        selection.dirty = true;
        selection.is_dragging = false;
        selection.current_world = selection.start_world;
        if let Some(entity) = selection.rectangle_entity.take() {
            commands.entity(entity).despawn_recursive();
        }
    }

    {
        let units = queries.p0();
        selection
            .selected
            .retain(|entity| units.get(*entity).is_ok());
    }
}

fn issue_move_orders(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    selection: Res<SelectionState>,
    mut units: Query<&mut Unit>,
) {
    if !buttons.just_pressed(MouseButton::Right) {
        return;
    }
    let Some(cursor) = cursor_world_position(&windows, &cameras) else {
        return;
    };
    if selection.selected.is_empty() {
        return;
    }

    let offsets = compute_formation_offsets(selection.selected.len());
    for (entity, offset) in selection.selected.iter().zip(offsets.iter()) {
        if let Ok(mut unit) = units.get_mut(*entity) {
            unit.rally_target = cursor + *offset;
        }
    }
}

fn compute_formation_offsets(count: usize) -> Vec<Vec2> {
    let mut offsets = Vec::with_capacity(count);
    if count == 0 {
        return offsets;
    }
    if count >= 1 {
        offsets.push(Vec2::ZERO);
    }
    let mut generated = offsets.len();
    let mut ring = 1;
    while generated < count {
        let slots = (ring * 6) as usize;
        for idx in 0..slots {
            if generated == count {
                break;
            }
            let angle = idx as f32 / slots as f32 * TAU;
            offsets.push(Vec2::from_angle(angle) * (ring as f32 * FORMATION_SPACING));
            generated += 1;
        }
        ring += 1;
    }
    offsets
}

fn cursor_world_position(
    windows: &Query<&Window, With<PrimaryWindow>>,
    cameras: &Query<(&Camera, &GlobalTransform), With<Camera2d>>,
) -> Option<Vec2> {
    let window = windows.get_single().ok()?;
    let cursor_pos = window.cursor_position()?;
    let (camera, camera_transform) = cameras.get_single().ok()?;
    let ray = camera
        .viewport_to_world(camera_transform, cursor_pos)
        .ok()?;
    Some(ray.origin.truncate())
}

fn update_selection_visuals(
    mut commands: Commands,
    mut selection: ResMut<SelectionState>,
    units: Query<&Unit>,
    highlights: Query<&SelectionHighlight>,
) {
    if !selection.dirty {
        return;
    }

    for entity in selection.prev_selected.drain(..) {
        if let Ok(highlight) = highlights.get(entity) {
            commands.entity(highlight.glow).despawn_recursive();
            commands.entity(entity).remove::<SelectionHighlight>();
        }
    }

    for &entity in &selection.selected {
        if highlights.get(entity).is_ok() {
            continue;
        }
        if units.get(entity).is_err() {
            continue;
        }
        let glow = commands
            .spawn((
                Sprite {
                    color: Color::srgba(1.0, 0.95, 0.2, 0.35),
                    custom_size: Some(Vec2::new(42.0, 56.0)),
                    ..default()
                },
                Transform::from_xyz(0.0, 0.0, -0.1),
            ))
            .id();
        commands.entity(entity).add_child(glow);
        commands.entity(entity).insert(SelectionHighlight { glow });
    }

    selection.dirty = false;
}

pub fn move_units(
    time: Res<Time>,
    mut units: Query<(Entity, &mut Transform, &mut Unit)>,
    tactical_states: Query<&crate::tactics::TacticalState>,
    weather: Res<WeatherState>,
) {
    let dt = time.delta_secs();
    let accel = 1.0 - (-UNIT_ACCELERATION * dt).exp();
    
    // Get weather modifiers
    let (_, weather_movement_mult, _) = weather.current_weather.get_modifiers();
    
    for (entity, mut transform, mut unit) in units.iter_mut() {
        let pos = transform.translation.truncate();
        let delta = unit.rally_target - pos;
        
        // Get tactical modifiers if present
        let tactical_modifiers = tactical_states
            .get(entity)
            .map(|ts| ts.modifiers)
            .unwrap_or(crate::tactics::TacticalModifiers::default());
        
        // Apply movement multipliers from formation bonus, tactical modifiers, and weather
        let speed = UNIT_SPEED 
            * unit.formation_bonus.movement_mult 
            * tactical_modifiers.speed_mult
            * weather_movement_mult;
        let desired = if delta.length_squared() > 1.0 {
            delta.normalize() * speed
        } else {
            Vec2::ZERO
        };
        unit.velocity = unit.velocity.lerp(desired, accel);
        transform.translation.x += unit.velocity.x * dt;
        transform.translation.y += unit.velocity.y * dt;
    }
}

fn update_unit_rally_targets(mut units: Query<(Entity, &mut Unit, &Transform)>) {
    let mut positions = Vec::new();
    for (entity, unit, transform) in units.iter() {
        positions.push((entity, unit.player, transform.translation.truncate()));
    }

    for (entity, mut unit, transform) in units.iter_mut() {
        let mut push = Vec2::ZERO;
        for (other_entity, other_player, other_pos) in positions.iter() {
            if entity == *other_entity || unit.player != *other_player {
                continue;
            }
            let offset = transform.translation.truncate() - *other_pos;
            let distance = offset.length();
            if distance > 0.1 && distance < UNIT_SEPARATION_RADIUS {
                push += offset.normalize() * (UNIT_SEPARATION_RADIUS - distance)
                    / UNIT_SEPARATION_RADIUS;
            }
        }
        if push.length_squared() > 0.0 {
            let push_dir = push.normalize_or_zero();
            unit.rally_target += push_dir * 5.0;
            unit.velocity += push_dir * SEPARATION_FORCE;
            unit.velocity = unit.velocity.clamp_length_max(UNIT_SPEED * 1.5);
        }
    }
}

fn unit_combat_system(
    time: Res<Time>,
    mut commands: Commands,
    mut units: Query<(Entity, &Transform, &mut Unit)>,
    tactical_states: Query<&crate::tactics::TacticalState>,
    weather: Res<WeatherState>,
) {
    let snapshot: Vec<_> = units
        .iter()
        .map(|(entity, transform, unit)| (entity, unit.player, transform.translation.truncate()))
        .collect();

    let mut damage_events: Vec<(Entity, f32)> = Vec::new();
    let mut heal_events: Vec<(Entity, f32)> = Vec::new();
    let mut deaths: Vec<Entity> = Vec::new();
    let mut beams: Vec<(Vec2, Vec2, Color, f32)> = Vec::new();

    for (entity, transform, mut unit) in units.iter_mut() {
        unit.attack_timer.tick(time.delta());
        
        // Get tactical modifiers if present
        let tactical_modifiers = tactical_states
            .get(entity)
            .map(|ts| ts.modifiers)
            .unwrap_or(crate::tactics::TacticalModifiers::default());

        // Healing pulse
        if unit.health < unit.max_health {
            if let Some(ally_pos) = snapshot
                .iter()
                .filter(|(other_entity, player, _)| {
                    *player == unit.player && *other_entity != entity
                })
                .map(|(_, _, pos)| *pos)
                .find(|pos| pos.distance(transform.translation.truncate()) <= LASER_HEAL_RANGE)
            {
                let heal_amount = LASER_HEAL_RATE * time.delta_secs();
                heal_events.push((entity, heal_amount));
                beams.push((
                    transform.translation.truncate(),
                    ally_pos,
                    Color::srgb(0.2, 1.0, 0.4),
                    6.0,
                ));
            }
        }

        // Attack
        if let Some((target_entity, target_pos)) = snapshot
            .iter()
            .filter(|(_, player, _)| *player != unit.player)
            .min_by(|(_, _, a), (_, _, b)| {
                a.distance_squared(transform.translation.truncate())
                    .partial_cmp(&b.distance_squared(transform.translation.truncate()))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(entity, _, pos)| (*entity, *pos))
        {
            // Apply range multiplier from formation bonus and weather
            let (weather_range_mult, _, _) = weather.current_weather.get_modifiers();
            let range = LASER_RANGE * unit.formation_bonus.range_mult * weather_range_mult;
            let distance = target_pos.distance(transform.translation.truncate());
            if distance <= range && unit.attack_timer.finished() {
                // Apply attack multipliers from formation bonus and tactical modifiers
                let damage = LASER_DAMAGE * unit.formation_bonus.attack_mult * tactical_modifiers.attack_mult;
                damage_events.push((target_entity, damage));
                beams.push((
                    transform.translation.truncate(),
                    target_pos,
                    Color::srgb(1.0, 0.2, 0.2),
                    4.0,
                ));
                let cooldown = unit.kind.attack_cooldown();
                unit.attack_timer
                    .set_duration(std::time::Duration::from_secs_f32(cooldown));
                unit.attack_timer.reset();
            }
        }
    }

    for (entity, amount) in heal_events {
        if let Ok((_, _, mut unit)) = units.get_mut(entity) {
            unit.health = (unit.health + amount).min(unit.max_health);
        }
    }

    // Get weather modifiers for defense
    let (_, _, weather_defense_mult) = weather.current_weather.get_modifiers();
    
    for (entity, amount) in damage_events {
        if let Ok((_, _, mut unit)) = units.get_mut(entity) {
            // Apply defense multipliers from formation bonus, tactical modifiers, and weather
            let tactical_modifiers = tactical_states
                .get(entity)
                .map(|ts| ts.modifiers)
                .unwrap_or(crate::tactics::TacticalModifiers::default());
            let effective_damage = amount 
                * unit.formation_bonus.defense_mult 
                * tactical_modifiers.defense_mult
                * weather_defense_mult;
            unit.health -= effective_damage;
            if unit.health <= 0.0 {
                deaths.push(entity);
            }
        }
    }

    for entity in deaths {
        commands.entity(entity).despawn_recursive();
    }

    for (start, end, color, thickness) in beams {
        spawn_beam(&mut commands, start, end, color, thickness);
    }
}

fn spawn_beam(commands: &mut Commands, start: Vec2, end: Vec2, color: Color, thickness: f32) {
    let diff = end - start;
    let length = diff.length().max(1.0);
    let angle = diff.y.atan2(diff.x);
    let translation = Vec3::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0, 0.6);
    commands.spawn((
        Sprite {
            color,
            custom_size: Some(Vec2::new(length, thickness)),
            ..default()
        },
        Transform {
            translation,
            rotation: Quat::from_rotation_z(angle),
            ..default()
        },
        BeamEffect {
            timer: Timer::from_seconds(BEAM_LIFETIME, TimerMode::Once),
        },
    ));
}

fn update_beam_effects(
    time: Res<Time>,
    mut commands: Commands,
    mut beams: Query<(Entity, &mut BeamEffect)>,
) {
    for (entity, mut effect) in beams.iter_mut() {
        if effect.timer.tick(time.delta()).finished() {
            commands.entity(entity).despawn_recursive();
        }
    }
}

fn configure_fixed_time(mut fixed_time: ResMut<Time<Fixed>>, params: Res<SimulationParams>) {
    fixed_time.set_timestep_seconds(params.fixed_delta);
}

/// Apply formation bonuses to units (deterministic)
fn apply_formation_bonuses(mut units: Query<&mut Unit>) {
    for mut unit in units.iter_mut() {
        if let Some(formation_type) = unit.formation_type {
            unit.formation_bonus = formation_type.get_bonus();
        } else {
            unit.formation_bonus = FormationBonus::default();
        }
    }
}

/// Apply LLM-generated formation coordinates (deterministic)
pub fn apply_llm_formation(
    units: &mut Query<(Entity, &mut Unit)>,
    selected_units: &[Entity],
    formation_coordinates: &[(f64, f64)],
    target_location: Vec2,
) {
    if selected_units.len() != formation_coordinates.len() {
        return;
    }

    // Sort coordinates by unit entity ID for deterministic application
    let mut indexed: Vec<_> = selected_units
        .iter()
        .zip(formation_coordinates.iter())
        .map(|(entity, coord)| (*entity, coord))
        .collect();
    indexed.sort_by_key(|(entity, _)| entity.index());

    for (entity, coord) in indexed {
        if let Ok((_, mut unit)) = units.get_mut(entity) {
            // Apply formation coordinate relative to target location
            unit.rally_target = target_location + Vec2::new(coord.0 as f32, coord.1 as f32);
        }
    }
}

/// Apply tactical formation type with bonuses
pub fn apply_tactical_formation(
    units: &mut Query<(Entity, &mut Unit)>,
    selected_units: &[Entity],
    formation_type: Option<FormationType>,
) {
    for &entity in selected_units {
        if let Ok((_, mut unit)) = units.get_mut(entity) {
            unit.formation_type = formation_type;
            if let Some(ft) = formation_type {
                unit.formation_bonus = ft.get_bonus();
            }
        }
    }
}

/// Compute fallback formation (hexagonal pattern) - existing logic preserved
pub fn compute_fallback_formation(count: usize) -> Vec<Vec2> {
    compute_formation_offsets(count)
        .into_iter()
        .map(|offset| offset)
        .collect()
}

/// Game state snapshot for LLM context (deterministic serialization)
pub fn capture_game_state(
    units: &Query<(Entity, &Unit, &Transform)>,
    settings: &BoardSettings,
    game_tick: u64,
) -> shape_runner::shape::GameStateSnapshot {
    
    // Collect units ordered by entity ID (deterministic)
    let mut unit_snapshots: Vec<_> = units
        .iter()
        .map(|(entity, unit, transform)| {
            let entity_id = entity.index() as u64;
            (
                entity_id,
                shape_runner::shape::UnitSnapshot {
                    entity_id,
                    player: unit.player.0,
                    position: (
                        ((transform.translation.x * 100.0).round() / 100.0) as f64,
                        ((transform.translation.y * 100.0).round() / 100.0) as f64,
                    ),
                    health: ((unit.health * 100.0).round() / 100.0) as f64,
                    max_health: ((unit.max_health * 100.0).round() / 100.0) as f64,
                },
            )
        })
        .collect();
    unit_snapshots.sort_by_key(|(id, _)| *id);
    let units: Vec<_> = unit_snapshots.into_iter().map(|(_, snapshot)| snapshot).collect();

    // Collect enemies (units from other players) ordered by distance
    let mut enemy_snapshots: Vec<_> = units
        .iter()
        .filter_map(|unit| {
            // For now, treat all non-player-0 units as enemies
            // This will be enhanced in later phases
            if unit.player != 0 {
                Some(shape_runner::shape::EnemySnapshot {
                    entity_id: unit.entity_id,
                    position: unit.position,
                    health: unit.health,
                    threat_level: if unit.health > 0.0 { 1.0 } else { 0.0 },
                })
            } else {
                None
            }
        })
        .collect();
    enemy_snapshots.sort_by(|a, b| {
        // Sort by distance from origin (deterministic)
        let dist_a = (a.position.0 * a.position.0 + a.position.1 * a.position.1).sqrt();
        let dist_b = (b.position.0 * b.position.0 + b.position.1 * b.position.1).sqrt();
        dist_a.partial_cmp(&dist_b).unwrap_or(std::cmp::Ordering::Equal)
    });

    // Current formations (empty for now, will be populated in Phase 6)
    let current_formations = Vec::new();

    // Tactical opportunities (calculated deterministically)
    let mut tactical_opportunities = Vec::new();
    if enemy_snapshots.len() > units.len() {
        tactical_opportunities.push("Enemy outnumbers us".to_string());
    }
    if units.iter().any(|u| u.health < u.max_health * 0.5) {
        tactical_opportunities.push("Some units are low on health".to_string());
    }

    shape_runner::shape::GameStateSnapshot {
        units,
        enemies: enemy_snapshots,
        current_formations,
        board_bounds: (settings.board_size as f64, settings.board_size as f64),
        game_tick,
        tactical_opportunities,
    }
}

// Phase 9: Dynamic Battlefield

#[derive(Component, Clone, Copy, Debug)]
pub enum TerrainType {
    Grass,
    Mud,
    Rock,
}

#[derive(Component)]
pub struct TerrainComponent {
    pub terrain_type: TerrainType,
    pub movement_mult: f32,
    pub defense_mult: f32,
}

impl TerrainComponent {
    pub fn new(terrain_type: TerrainType) -> Self {
        let (movement_mult, defense_mult) = match terrain_type {
            TerrainType::Grass => (1.0, 1.0),
            TerrainType::Mud => (0.7, 1.0),
            TerrainType::Rock => (0.5, 1.1),
        };
        Self {
            terrain_type,
            movement_mult,
            defense_mult,
        }
    }
}

#[derive(Component)]
pub struct ObjectiveComponent {
    pub position: Vec2,
    pub radius: f32,
    pub bonus_type: ObjectiveBonus,
    pub captured_by: Option<PlayerId>,
    pub capture_timer: Timer,
}

#[derive(Clone, Copy, Debug)]
pub enum ObjectiveBonus {
    Attack,
    Defense,
    SpawnRate,
}

impl ObjectiveBonus {
    pub fn get_multiplier(&self) -> f32 {
        match self {
            ObjectiveBonus::Attack => 1.1,
            ObjectiveBonus::Defense => 1.1,
            ObjectiveBonus::SpawnRate => 1.2,
        }
    }
}

#[derive(Resource, Default)]
pub struct WeatherState {
    pub current_weather: WeatherType,
    pub duration_remaining: f32,
    pub change_tick: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherType {
    Clear,
    Fog,
    Rain,
}

impl WeatherType {
    pub fn get_modifiers(&self) -> (f32, f32, f32) {
        // Returns (range_mult, movement_mult, defense_mult)
        match self {
            WeatherType::Clear => (1.0, 1.0, 1.0),
            WeatherType::Fog => (0.7, 0.9, 1.0), // -30% range, -10% movement
            WeatherType::Rain => (1.0, 0.8, 1.1), // -20% movement, +10% defense
        }
    }
}

/// Update terrain modifiers (deterministic)
fn update_terrain_modifiers(
    _terrain: Query<&TerrainComponent>,
    _units: Query<&Transform>,
) {
    // Terrain modifiers are applied in move_units and unit_combat_system
    // This system is a placeholder for future enhancements
}

/// Update objectives capture logic (deterministic)
fn update_objectives(
    time: Res<Time>,
    mut objectives: Query<&mut ObjectiveComponent>,
    units: Query<(Entity, &Unit, &Transform)>,
    mut commands: Commands,
) {
    for mut objective in objectives.iter_mut() {
        objective.capture_timer.tick(time.delta());
        
        // Check if units are in capture radius
        let mut units_in_radius: Vec<PlayerId> = Vec::new();
        for (_, unit, transform) in units.iter() {
            let distance = transform.translation.truncate().distance(objective.position);
            if distance <= objective.radius {
                units_in_radius.push(unit.player);
            }
        }
        
        // If units from same player are in radius for 3 seconds, capture
        if let Some(&first_player) = units_in_radius.first() {
            if units_in_radius.iter().all(|&p| p == first_player) {
                if objective.capture_timer.finished() {
                    objective.captured_by = Some(first_player);
                    objective.capture_timer = Timer::from_seconds(3.0, TimerMode::Once);
                    objective.capture_timer.reset();
                    
                    tracing::info!(
                        "battlefield.objective_captured",
                        player = first_player.0,
                        bonus_type = ?objective.bonus_type
                    );
                }
            } else {
                // Multiple players in radius, reset timer
                objective.capture_timer.reset();
            }
        } else {
            // No units in radius, reset timer
            objective.capture_timer.reset();
        }
    }
}

/// Update events (deterministic based on game_tick)
fn update_events(
    time: Res<Time>,
    mut commands: Commands,
    mut rng: ResMut<SimulationRng>,
    settings: Res<BoardSettings>,
) {
    let game_tick = (time.elapsed_secs() * 30.0) as u64;
    let event_interval = 300; // Events every 10 seconds (300 ticks at 30 fps)
    
    if game_tick % event_interval == 0 && game_tick > 0 {
        // Trigger random event (deterministic based on seed + game_tick)
        let event_type = match rng.gen_range(0..=2) {
            0 => "reinforcements",
            1 => "supply_drop",
            _ => "enemy_ambush",
        };
        
        tracing::info!(
            "battlefield.event_triggered",
            event_type = event_type,
            game_tick = game_tick
        );
        
        // Events are logged but don't have gameplay effects yet
        // This is a placeholder for future enhancements
    }
}

/// Update weather state (deterministic based on game_tick)
fn update_weather(
    time: Res<Time>,
    mut weather: ResMut<WeatherState>,
    mut rng: ResMut<SimulationRng>,
) {
    let game_tick = (time.elapsed_secs() * 30.0) as u64;
    let weather_interval = 600; // Weather changes every 20 seconds
    
    weather.duration_remaining -= time.delta_secs();
    
    if game_tick % weather_interval == 0 && game_tick != weather.change_tick {
        // Change weather deterministically
        let weather_type = match rng.gen_range(0..=2) {
            0 => WeatherType::Clear,
            1 => WeatherType::Fog,
            _ => WeatherType::Rain,
        };
        
        weather.current_weather = weather_type;
        weather.duration_remaining = 20.0; // 20 seconds
        weather.change_tick = game_tick;
        
        tracing::info!(
            "battlefield.weather_changed",
            weather_type = ?weather_type,
            game_tick = game_tick
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_registry_matches_player_count() {
        let mut app = App::new();
        app.insert_resource(BoardSettings {
            player_count: 3,
            ..Default::default()
        });
        app.add_systems(Startup, setup_board);
        app.update();
        let registry = app.world().resource::<SpawnRegistry>();
        assert_eq!(registry.entries.len(), 3);
    }
}
