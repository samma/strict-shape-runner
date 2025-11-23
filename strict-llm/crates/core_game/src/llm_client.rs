use bevy::prelude::Entity;
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::Mutex;

use crate::command::CommandError;
use shape_runner::client::ShapeRunnerClientWrapper;
use shape_runner::shape::{TacticalCommandInput, TacticalCommandOutput};

/// LLM client for communicating with shape-runner service
#[derive(Clone)]
pub struct LlmClient {
    base_url: String,
    timeout_secs: u64,
    max_retries: u32,
    client: Arc<Mutex<Option<ShapeRunnerClientWrapper>>>,
}

#[derive(Error, Debug)]
pub enum LlmClientError {
    #[error("Network error: {0}")]
    NetworkError(String),
    #[error("Timeout error")]
    TimeoutError,
    #[error("Validation error: {0}")]
    ValidationError(String),
    #[error("Service unavailable")]
    ServiceUnavailable,
}

impl LlmClient {
    /// Create new LLM client with configuration from environment variables
    pub fn new() -> Self {
        let base_url = std::env::var("SHAPE_RUNNER_URL")
            .unwrap_or_else(|_| "http://localhost:50051".to_string());
        let timeout_secs = std::env::var("LLM_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(5);
        let max_retries = std::env::var("LLM_MAX_RETRIES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3);

        Self {
            base_url,
            timeout_secs,
            max_retries,
            client: Arc::new(Mutex::new(None)),
        }
    }

    /// Ensure client connection is established
    async fn ensure_connected(&self) -> Result<(), LlmClientError> {
        let mut client_guard = self.client.lock().await;
        if client_guard.is_none() {
            match ShapeRunnerClientWrapper::connect(self.base_url.clone()).await {
                Ok(client) => {
                    *client_guard = Some(client);
                }
                Err(e) => {
                    tracing::warn!("Failed to connect to shape-runner: {}", e);
                    return Err(LlmClientError::ServiceUnavailable);
                }
            }
        }
        Ok(())
    }

    /// Send tactical command request to shape-runner service
    pub async fn send_tactical_command(
        &self,
        command_text: &str,
        selected_units: &[bevy::prelude::Entity],
        game_state: &shape_runner::shape::GameStateSnapshot,
    ) -> Result<TacticalCommandOutput, LlmClientError> {
        let span = tracing::span!(
            tracing::Level::INFO,
            "llm.request",
            command_text = command_text,
            selected_count = selected_units.len()
        )
        .entered();

        // Ensure connection
        if let Err(e) = self.ensure_connected().await {
            tracing::warn!("LLM service unavailable, using fallback");
            return Err(e);
        }

        // Convert Entity to u64 (using entity index as ID)
        let selected_unit_ids: Vec<u64> = selected_units
            .iter()
            .map(|e| e.index() as u64)
            .collect();

        // Build input
        let input = TacticalCommandInput {
            command_text: command_text.to_string(),
            selected_units: selected_unit_ids.clone(),
            game_state: game_state.clone(),
        };

        // Try request with retries
        let mut last_error = None;
        for attempt in 0..self.max_retries {
            let client_guard = self.client.lock().await;
            if let Some(ref mut client) = *client_guard {
                let timeout = Duration::from_secs(self.timeout_secs);
                
                match client
                    .run_shape_with_timeout::<TacticalCommandInput, TacticalCommandOutput>(
                        "TacticalCommand".to_string(),
                        &input,
                        timeout,
                    )
                    .await
                {
                    Ok(output) => {
                        tracing::info!(
                            command_text = command_text,
                            attempt = attempt + 1,
                            "LLM request succeeded"
                        );
                        return Ok(output);
                    }
                    Err(e) => {
                        last_error = Some(e.to_string());
                        if attempt < self.max_retries - 1 {
                            tracing::warn!(
                                attempt = attempt + 1,
                                error = %e,
                                "LLM request failed, retrying"
                            );
                            // Reset connection on error
                            drop(client_guard);
                            let mut client_guard = self.client.lock().await;
                            *client_guard = None;
                            continue;
                        }
                    }
                }
            } else {
                return Err(LlmClientError::ServiceUnavailable);
            }
        }

        // All retries failed
        tracing::error!(
            command_text = command_text,
            error = ?last_error,
            "LLM request failed after all retries"
        );
        Err(LlmClientError::NetworkError(
            last_error.unwrap_or_else(|| "Unknown error".to_string()),
        ))
    }

    /// Generate fallback formation (hexagonal pattern)
    pub fn generate_fallback_formation(unit_count: usize) -> Vec<(f64, f64)> {
        let mut coordinates = Vec::with_capacity(unit_count);
        
        if unit_count == 0 {
            return coordinates;
        }

        // Center unit
        coordinates.push((0.0, 0.0));
        
        if unit_count == 1 {
            return coordinates;
        }

        // Hexagonal pattern
        let mut ring = 1;
        let mut generated = 1;
        let spacing = 60.0;

        while generated < unit_count {
            let slots = ring * 6;
            for idx in 0..slots {
                if generated >= unit_count {
                    break;
                }
                let angle = (idx as f64 / slots as f64) * std::f64::consts::TAU;
                let x = angle.cos() * (ring as f64 * spacing);
                let y = angle.sin() * (ring as f64 * spacing);
                coordinates.push((x, y));
                generated += 1;
            }
            ring += 1;
        }

        coordinates
    }
}

impl Default for LlmClient {
    fn default() -> Self {
        Self::new()
    }
}

/// Convert LlmClientError to CommandError
impl From<LlmClientError> for CommandError {
    fn from(err: LlmClientError) -> Self {
        match err {
            LlmClientError::NetworkError(msg) => CommandError::NetworkError(msg),
            LlmClientError::TimeoutError => CommandError::TimeoutError,
            LlmClientError::ValidationError(msg) => CommandError::ValidationError(msg),
            LlmClientError::ServiceUnavailable => CommandError::ServiceUnavailable,
        }
    }
}

