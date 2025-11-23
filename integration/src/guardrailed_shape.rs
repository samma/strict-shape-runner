use anyhow::{anyhow, Result};
use serde::{de::DeserializeOwned, Serialize};
use shape_runner::client::ShapeRunnerClientWrapper;
use std::time::Duration;

use crate::validation::{ValidationResult, Validator};

/// Wrapper that applies guardrails/validation to shape-runner shapes
pub struct GuardrailedShape {
    client: ShapeRunnerClientWrapper,
    input_validators: Vec<Box<dyn Fn(&str) -> Result<ValidationResult> + Send + Sync>>,
    output_validators: Vec<Box<dyn Fn(&str) -> Result<ValidationResult> + Send + Sync>>,
}

impl GuardrailedShape {
    /// Create a new guardrailed shape wrapper
    pub async fn connect(server_addr: String) -> Result<Self> {
        let client = ShapeRunnerClientWrapper::connect(server_addr).await?;
        Ok(Self {
            client,
            input_validators: Vec::new(),
            output_validators: Vec::new(),
        })
    }

    /// Add an input validator
    pub fn with_input_validator<F>(mut self, validator: F) -> Self
    where
        F: Fn(&str) -> Result<ValidationResult> + Send + Sync + 'static,
    {
        self.input_validators.push(Box::new(validator));
        self
    }

    /// Add an output validator
    pub fn with_output_validator<F>(mut self, validator: F) -> Self
    where
        F: Fn(&str) -> Result<ValidationResult> + Send + Sync + 'static,
    {
        self.output_validators.push(Box::new(validator));
        self
    }

    /// Execute a shape with guardrails applied
    pub async fn run_shape<I, O>(
        &mut self,
        shape_id: String,
        input: &I,
    ) -> Result<O>
    where
        I: Serialize,
        O: DeserializeOwned,
    {
        // Serialize input for validation
        let input_json = serde_json::to_string(input)?;

        // Apply input validators
        for validator in &self.input_validators {
            let result = validator(&input_json)?;
            if !result.passed {
                return Err(anyhow!(
                    "Input validation failed: {}. Details: {:?}",
                    result.message,
                    result.details
                ));
            }
        }

        // Execute the shape
        let output: O = self.client.run_shape(shape_id, input).await?;

        // Serialize output for validation
        let output_json = serde_json::to_string(&output)?;

        // Apply output validators
        for validator in &self.output_validators {
            let result = validator(&output_json)?;
            if !result.passed {
                return Err(anyhow!(
                    "Output validation failed: {}. Details: {:?}",
                    result.message,
                    result.details
                ));
            }
        }

        Ok(output)
    }

    /// Execute a shape with timeout and guardrails
    pub async fn run_shape_with_timeout<I, O>(
        &mut self,
        shape_id: String,
        input: &I,
        timeout: Duration,
    ) -> Result<O>
    where
        I: Serialize,
        O: DeserializeOwned,
    {
        // Serialize input for validation
        let input_json = serde_json::to_string(input)?;

        // Apply input validators
        for validator in &self.input_validators {
            let result = validator(&input_json)?;
            if !result.passed {
                return Err(anyhow!(
                    "Input validation failed: {}. Details: {:?}",
                    result.message,
                    result.details
                ));
            }
        }

        // Execute the shape with timeout
        let output: O = self
            .client
            .run_shape_with_timeout(shape_id, input, timeout)
            .await?;

        // Serialize output for validation
        let output_json = serde_json::to_string(&output)?;

        // Apply output validators
        for validator in &self.output_validators {
            let result = validator(&output_json)?;
            if !result.passed {
                return Err(anyhow!(
                    "Output validation failed: {}. Details: {:?}",
                    result.message,
                    result.details
                ));
            }
        }

        Ok(output)
    }
}

