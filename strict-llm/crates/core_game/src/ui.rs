use bevy::prelude::*;
use bevy::input::keyboard::KeyboardInput;

use crate::command::{CommandQueue, PendingCommand};
use crate::gameplay::SimulationParams;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb_u8(8, 10, 24)))
            .init_resource::<CommandInputState>()
            .add_systems(Startup, setup_ui)
            .add_systems(Update, (update_debug_hud, handle_command_input, update_command_ui));
    }
}

#[derive(Resource, Default)]
pub struct CommandInputState {
    pub input_text: String,
    pub is_focused: bool,
    pub next_command_id: u64,
}

#[derive(Component)]
struct DebugHud;

#[derive(Component)]
struct CommandInputPanel;

#[derive(Component)]
struct CommandInputField;

#[derive(Component)]
struct CommandStatus;

#[derive(Component)]
struct CommandHistory;

fn setup_ui(mut commands: Commands) {
    commands.spawn(Camera2d);

    commands.spawn((
        Text::new("Booting core game…"),
        TextFont {
            font_size: 18.0,
            ..default()
        },
        TextColor(Color::srgb(0.86, 0.93, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(16.0),
            left: Val::Px(16.0),
            ..default()
        },
        DebugHud,
    ));

    // Command input panel at bottom of screen
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(0.0),
            left: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Px(200.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
        CommandInputPanel,
    ));

    // Command input field
    commands.spawn((
        Text::new("Command your troops..."),
        TextFont {
            font_size: 16.0,
            ..default()
        },
        TextColor(Color::srgb(0.9, 0.9, 0.9)),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(20.0),
            left: Val::Px(20.0),
            width: Val::Percent(70.0),
            height: Val::Px(40.0),
            ..default()
        },
        CommandInputField,
    ));

    // Command status indicator
    commands.spawn((
        Text::new("Ready"),
        TextFont {
            font_size: 14.0,
            ..default()
        },
        TextColor(Color::srgb(0.2, 1.0, 0.2)),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(20.0),
            right: Val::Px(20.0),
            ..default()
        },
        CommandStatus,
    ));
}

fn update_debug_hud(
    mut text: Query<&mut Text, With<DebugHud>>,
    params: Option<Res<SimulationParams>>,
    time: Res<Time>,
) {
    if let Ok(mut text) = text.get_single_mut() {
        let (seed, fixed_dt) = params
            .map(|p| (p.seed, p.fixed_delta))
            .unwrap_or((0, 1.0 / 60.0));
        let content = format!(
            "Core Game Sandbox\nseed: {seed}\nfixed Δt: {fixed_dt:.4}s\nframe Δt: {:.2}ms\n\nDrag LMB to select units, release to confirm. Right-click to move.\nSet SANDBOX_SCENE=rts_board to load the RTS sandbox.",
            time.delta_secs() * 1000.0
        );
        content.clone_into(&mut **text);
    }
}

fn handle_command_input(
    mut keyboard_input: EventReader<KeyboardInput>,
    mut command_input_state: ResMut<CommandInputState>,
    mut command_queue: ResMut<CommandQueue>,
    selection: Option<Res<crate::gameplay::SelectionState>>,
    time: Res<Time>,
) {
    for event in keyboard_input.read() {
        if event.state == bevy::input::ButtonState::Pressed {
            match event.key_code {
                bevy::input::keyboard::KeyCode::Enter => {
                    // Submit command
                    if !command_input_state.input_text.is_empty() && command_input_state.input_text.len() <= 500 {
                        let selected_units = selection
                            .as_ref()
                            .map(|s| s.selected.clone())
                            .unwrap_or_default();
                        
                        let command = PendingCommand {
                            command_id: command_input_state.next_command_id,
                            command_text: command_input_state.input_text.clone(),
                            selected_units,
                            timestamp: time.elapsed_secs(),
                        };
                        
                        command_queue.enqueue(command);
                        command_input_state.next_command_id += 1;
                        command_input_state.input_text.clear();
                        
                        tracing::info!(
                            command_id = command_input_state.next_command_id - 1,
                            command_text = command.command_text.as_str(),
                            "Command submitted"
                        );
                    }
                }
                bevy::input::keyboard::KeyCode::Escape => {
                    // Clear input
                    command_input_state.input_text.clear();
                }
                bevy::input::keyboard::KeyCode::Tab => {
                    // Toggle focus (placeholder - full keyboard input handling would be more complex)
                    command_input_state.is_focused = !command_input_state.is_focused;
                }
                _ => {
                    // For now, just a placeholder - full text input would require more complex handling
                    // In a real implementation, you'd use Bevy's text input system or a UI library
                }
            }
        }
    }
}

fn update_command_ui(
    mut input_field: Query<&mut Text, (With<CommandInputField>, Without<CommandStatus>)>,
    mut status: Query<&mut Text, (With<CommandStatus>, Without<CommandInputField>)>,
    command_input_state: Res<CommandInputState>,
    command_queue: Res<CommandQueue>,
) {
    // Update input field text
    if let Ok(mut text) = input_field.get_single_mut() {
        let display_text = if command_input_state.input_text.is_empty() {
            "Command your troops...".to_string()
        } else {
            command_input_state.input_text.clone()
        };
        display_text.clone_into(&mut **text);
    }

    // Update status indicator
    if let Ok(mut text) = status.get_single_mut() {
        let queue_len = command_queue.len();
        let (status_text, color) = if queue_len > 0 {
            (format!("Processing ({})", queue_len), Color::srgb(1.0, 0.95, 0.2))
        } else {
            ("Ready".to_string(), Color::srgb(0.2, 1.0, 0.2))
        };
        status_text.clone_into(&mut **text);
        // Text color is set via TextColor component, not directly on Text
        // For now, we'll update the text content only
    }
}
