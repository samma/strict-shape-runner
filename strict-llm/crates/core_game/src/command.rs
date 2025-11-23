use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use thiserror::Error;

// Re-export shape-runner types for convenience
pub use shape_runner::shape::{
    GameStateSnapshot, UnitSnapshot, EnemySnapshot, FormationSnapshot,
};

// Command system for natural language tactical commands

/// Command processing system for natural language tactical commands
pub struct CommandPlugin;

impl Plugin for CommandPlugin {
    fn build(&self, app: &mut App) {
        // Initialize channel first
        let (tx, rx) = mpsc::channel(100);
        
        app.init_resource::<CommandQueue>()
            .insert_resource(CommandTaskChannel { sender: tx })
            .insert_resource(ExecutedCommandQueue {
                queue: Arc::new(Mutex::new(Vec::new())),
                receiver: Some(rx),
            })
            .init_resource::<CommandHistory>()
            .init_resource::<PendingCommandMap>()
            .init_resource::<crate::llm_client::LlmClient>()
            .add_systems(
                Update,
                process_command_queue.before(apply_executed_commands),
            )
            .add_systems(
                FixedUpdate,
                (receive_executed_commands, apply_executed_commands),
            );
    }
}

#[derive(Resource, Default)]
pub struct CommandQueue {
    queue: Arc<Mutex<Vec<PendingCommand>>>,
}

#[derive(Resource)]
pub struct ExecutedCommandQueue {
    queue: Arc<Mutex<Vec<ExecutedCommand>>>,
    receiver: Option<mpsc::Receiver<ExecutedCommand>>,
}

#[derive(Resource)]
pub struct CommandTaskChannel {
    sender: mpsc::Sender<ExecutedCommand>,
}

#[derive(Resource, Default)]
pub struct CommandHistory {
    history: Vec<CommandHistoryEntry>,
}

/// Map from command_id to pending command data (for tracking selected units)
#[derive(Resource, Default)]
pub struct PendingCommandMap {
    map: std::collections::HashMap<u64, PendingCommand>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingCommand {
    pub command_id: u64,
    pub command_text: String,
    pub selected_units: Vec<Entity>,
    pub timestamp: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutedCommand {
    pub command_id: u64,
    pub result: CommandResult,
    pub timestamp: f64,
    pub execution_seed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandHistoryEntry {
    pub command_id: u64,
    pub command_text: String,
    pub timestamp: f64,
    pub result: CommandResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CommandResult {
    Success {
        formation_type: Option<String>,
        tactical_action: String,
        formation_coordinates: Vec<(f64, f64)>,
    },
    Error {
        error_type: String,
        error_message: String,
    },
    Fallback {
        reason: String,
        formation_coordinates: Vec<(f64, f64)>,
    },
}

#[derive(Error, Debug)]
pub enum CommandError {
    #[error("Network error: {0}")]
    NetworkError(String),
    #[error("Validation error: {0}")]
    ValidationError(String),
    #[error("Timeout error")]
    TimeoutError,
    #[error("Service unavailable")]
    ServiceUnavailable,
}

impl CommandQueue {
    pub fn enqueue(&self, command: PendingCommand) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.push(command);
        }
    }

    pub fn dequeue(&self) -> Option<PendingCommand> {
        if let Ok(mut queue) = self.queue.lock() {
            queue.pop()
        } else {
            None
        }
    }

    pub fn len(&self) -> usize {
        if let Ok(queue) = self.queue.lock() {
            queue.len()
        } else {
            0
        }
    }
}

impl ExecutedCommandQueue {
    pub fn enqueue(&self, command: ExecutedCommand) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.push(command);
        }
    }

    pub fn dequeue_all(&self) -> Vec<ExecutedCommand> {
        if let Ok(mut queue) = self.queue.lock() {
            std::mem::take(&mut *queue)
        } else {
            Vec::new()
        }
    }
}

/// Receive executed commands from async tasks (non-blocking)
fn receive_executed_commands(
    mut executed_queue: ResMut<ExecutedCommandQueue>,
) {
    if let Some(ref mut receiver) = executed_queue.receiver {
        // Try to receive all available commands (non-blocking)
        while let Ok(cmd) = receiver.try_recv() {
            executed_queue.enqueue(cmd);
        }
    }
}

impl CommandHistory {
    pub fn add(&mut self, entry: CommandHistoryEntry) {
        self.history.push(entry);
        // Keep only last 10 commands
        if self.history.len() > 10 {
            self.history.remove(0);
        }
    }

    pub fn get_recent(&self, count: usize) -> Vec<&CommandHistoryEntry> {
        let start = self.history.len().saturating_sub(count);
        self.history[start..].iter().collect()
    }
}

fn process_command_queue(
    mut command_queue: ResMut<CommandQueue>,
    mut pending_map: ResMut<PendingCommandMap>,
    task_channel: Res<CommandTaskChannel>,
    mut command_history: ResMut<CommandHistory>,
    units: Query<(Entity, &crate::gameplay::Unit, &Transform)>,
    settings: Res<crate::gameplay::BoardSettings>,
    time: Res<Time>,
    mut llm_client: ResMut<crate::llm_client::LlmClient>,
) {
    // Process one command per frame to avoid overwhelming the system
    if let Some(pending) = command_queue.dequeue() {
        let span = tracing::span!(
            tracing::Level::INFO,
            "command.process",
            command_id = pending.command_id,
            command_text = pending.command_text.as_str(),
            selected_count = pending.selected_units.len()
        )
        .entered();

        // Store pending command for later retrieval
        pending_map.map.insert(pending.command_id, pending.clone());

        // Calculate game tick (deterministic)
        let game_tick = (time.elapsed_secs() * 30.0) as u64;

        // Capture game state snapshot (returns shape-runner types)
        let game_state = crate::gameplay::capture_game_state(&units, &settings, game_tick);

        // Build command context (for future use in prompt enhancement)
        let _context = build_command_context(&game_state, &command_history);

        // Clone data for async task
        let command_id = pending.command_id;
        let command_text = pending.command_text.clone();
        let selected_units = pending.selected_units.clone();
        let game_state_clone = game_state.clone();
        let sender = task_channel.sender.clone();
        let client = llm_client.clone();
        let timestamp = time.elapsed_secs();
        let game_tick_clone = game_tick; // Capture game_tick for async task

        // Spawn async task for LLM request
        tokio::spawn(async move {
            let span = tracing::span!(
                tracing::Level::INFO,
                "llm.request",
                command_id = command_id,
                request_size_bytes = 0 // TODO: Calculate actual size
            )
            .entered();
            
            let start_time = std::time::Instant::now();
            let result = client
                .send_tactical_command(&command_text, &selected_units, &game_state_clone)
                .await;
            let response_time_ms = start_time.elapsed().as_millis() as u64;

            let executed = match result {
                Ok(output) => {
                    tracing::info!(
                        "llm.response",
                        command_id = command_id,
                        response_time_ms = response_time_ms,
                        success = true
                    );
                    
                    // Convert TacticalCommandOutput to CommandResult
                    let formation_coords: Vec<(f64, f64)> = output
                        .formation_coordinates
                        .iter()
                        .map(|c| (c.x, c.y))
                        .collect();

                    let command_result = CommandResult::Success {
                        formation_type: output.formation_type,
                        tactical_action: output.tactical_action,
                        formation_coordinates: formation_coords,
                        target_location: output.target_location.map(|c| (c.x, c.y)),
                        target_entity: output.target_entity,
                    };

                    ExecutedCommand {
                        command_id,
                        result: command_result,
                        timestamp,
                        execution_seed: command_id + game_tick_clone,
                    }
                }
                Err(e) => {
                    tracing::warn!(
                        "llm.error",
                        command_id = command_id,
                        error_type = "LLM request failed",
                        error_message = %e,
                        response_time_ms = response_time_ms
                    );
                    
                    // Use fallback formation
                    let fallback_coords = crate::llm_client::LlmClient::generate_fallback_formation(
                        selected_units.len()
                    );
                    let command_result = CommandResult::Fallback {
                        reason: format!("LLM error: {}", e),
                        formation_coordinates: fallback_coords,
                    };

                    ExecutedCommand {
                        command_id,
                        result: command_result,
                        timestamp,
                        execution_seed: command_id + game_tick_clone,
                    }
                }
            };

            // Send to channel (non-blocking)
            let _ = sender.send(executed).await;
        });
    }
}

fn apply_executed_commands(
    mut executed_queue: ResMut<ExecutedCommandQueue>,
    mut command_history: ResMut<CommandHistory>,
    mut pending_map: ResMut<PendingCommandMap>,
    mut units: Query<(Entity, &mut crate::gameplay::Unit, &Transform)>,
    mut commands: Commands,
    time: Res<Time>,
) {
    let executed_commands = executed_queue.dequeue_all();
    
    for cmd in executed_commands {
        let span = tracing::span!(
            tracing::Level::INFO,
            "command.execute",
            command_id = cmd.command_id,
            tactical_action = ?cmd.result
        )
        .entered();

        // Get pending command to retrieve selected units
        let selected_units = pending_map
            .map
            .remove(&cmd.command_id)
            .map(|p| p.selected_units)
            .unwrap_or_default();

        // Calculate game tick (deterministic)
        let game_tick = (time.elapsed_secs() * 30.0) as u64;

        match &cmd.result {
            CommandResult::Success {
                formation_type,
                tactical_action,
                formation_coordinates,
                target_location: cmd_target_location,
                target_entity: cmd_target_entity,
            } => {
                // Apply formation type to selected units
                if let Some(ft_str) = formation_type {
                    if let Some(ft) = crate::gameplay::FormationType::from_string(ft_str) {
                        for &entity in &selected_units {
                            if let Ok(mut unit) = units.get_mut(entity) {
                                unit.formation_type = Some(ft);
                                unit.formation_bonus = ft.get_bonus();
                            }
                        }
                    }
                }

                // Determine target location (use command output or fallback to unit center)
                let target_location = if let Some((x, y)) = cmd_target_location {
                    Vec2::new(x as f32, y as f32)
                } else if let Some(&first_entity) = selected_units.first() {
                    units
                        .get(first_entity)
                        .map(|(_, _, transform)| transform.translation.truncate())
                        .unwrap_or(Vec2::ZERO)
                } else {
                    Vec2::ZERO
                };

                // Convert target_entity from u64 to Entity if provided
                let target_entity_opt = cmd_target_entity.and_then(|id| {
                    // Find entity by index (this is a simplified approach)
                    // In a real implementation, we'd maintain a stable ID mapping
                    selected_units.first().copied() // Placeholder - would need proper entity lookup
                });

                // Apply tactical action to selected units
                if let Some(action) = crate::tactics::TacticalAction::from_string(tactical_action) {
                    let modifiers = action.get_modifiers();
                    
                    for &entity in &selected_units {
                        if let Ok(mut unit) = units.get_mut(entity) {
                            // Apply speed multiplier
                            unit.velocity *= modifiers.speed_mult;
                            
                            // Add tactical state component
                            commands.entity(entity).insert(crate::tactics::TacticalState {
                                action,
                                start_tick: game_tick,
                                target_entity: target_entity_opt,
                                modifiers,
                            });
                        }
                    }
                }

                // Apply formation coordinates if provided
                if !formation_coordinates.is_empty() && !selected_units.is_empty() {
                    // Apply LLM formation coordinates relative to target location
                    crate::gameplay::apply_llm_formation(
                        &mut units,
                        &selected_units,
                        formation_coordinates,
                        target_location,
                    );
                }

                tracing::info!(
                    command_id = cmd.command_id,
                    formation_type = ?formation_type,
                    tactical_action = tactical_action,
                    "Command executed successfully"
                );
            }
            CommandResult::Error {
                error_type,
                error_message,
            } => {
                tracing::warn!(
                    command_id = cmd.command_id,
                    error_type = error_type,
                    error_message = error_message,
                    "Command execution failed"
                );
            }
            CommandResult::Fallback { reason, formation_coordinates } => {
                // Apply fallback formation to selected units
                if !formation_coordinates.is_empty() && !selected_units.is_empty() {
                    let target_location = if let Some(&first_entity) = selected_units.first() {
                        units
                            .get(first_entity)
                            .map(|(_, _, transform)| transform.translation.truncate())
                            .unwrap_or(Vec2::ZERO)
                    } else {
                        Vec2::ZERO
                    };

                    crate::gameplay::apply_llm_formation(
                        &mut units,
                        &selected_units,
                        formation_coordinates,
                        target_location,
                    );
                }

                tracing::warn!(
                    command_id = cmd.command_id,
                    fallback_reason = reason,
                    "Command executed with fallback"
                );
            }
        }

        // Get command text from pending map before removing
        let command_text = pending_map
            .map
            .get(&cmd.command_id)
            .map(|p| p.command_text.clone())
            .unwrap_or_default();

        // Add to history
        command_history.add(CommandHistoryEntry {
            command_id: cmd.command_id,
            command_text,
            timestamp: cmd.timestamp,
            result: cmd.result.clone(),
        });
    }
}

/// Build command context for LLM (deterministic serialization)
pub fn build_command_context(
    game_state: &shape_runner::shape::GameStateSnapshot,
    command_history: &CommandHistory,
) -> String {
    let mut context = String::new();
    
    // Recent command history (last 5 commands)
    let recent = command_history.get_recent(5);
    if !recent.is_empty() {
        context.push_str("Recent commands:\n");
        for cmd in recent {
            context.push_str(&format!("- {}: {:?}\n", cmd.command_id, cmd.result));
        }
    }
    
    // Current formation state
    context.push_str(&format!("\nCurrent formations: {}\n", game_state.current_formations.len()));
    
    // Enemy threat assessment
    context.push_str(&format!("Enemy units: {}\n", game_state.enemies.len()));
    
    // Unit health summary
    let avg_health: f64 = if !game_state.units.is_empty() {
        game_state.units.iter().map(|u| u.health / u.max_health).sum::<f64>() / game_state.units.len() as f64
    } else {
        0.0
    };
    context.push_str(&format!("Average unit health: {:.2}%\n", avg_health * 100.0));
    
    // Tactical opportunities
    if !game_state.tactical_opportunities.is_empty() {
        context.push_str("\nTactical opportunities:\n");
        for opp in &game_state.tactical_opportunities {
            context.push_str(&format!("- {}\n", opp));
        }
    }
    
    // Limit context size (max 2000 characters)
    if context.len() > 2000 {
        context.truncate(2000);
        context.push_str("...");
    }
    
    context
}

/// Calculate hash of command context for caching
pub fn hash_context(context: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    context.hash(&mut hasher);
    hasher.finish()
}

// Game state snapshot types are now imported from shape-runner
// This ensures compatibility between game and LLM service

