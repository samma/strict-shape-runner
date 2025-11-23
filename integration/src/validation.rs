use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Result of validation check
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    pub passed: bool,
    pub message: String,
    pub details: Option<String>,
}

impl ValidationResult {
    pub fn pass(message: impl Into<String>) -> Self {
        Self {
            passed: true,
            message: message.into(),
            details: None,
        }
    }

    pub fn fail(message: impl Into<String>, details: Option<String>) -> Self {
        Self {
            passed: false,
            message: message.into(),
            details,
        }
    }
}

/// Validator trait for applying custom validation rules
pub trait Validator<T> {
    fn validate(&self, value: &T) -> Result<ValidationResult>;
}

/// No-op validator that always passes
pub struct NoOpValidator;

impl<T> Validator<T> for NoOpValidator {
    fn validate(&self, _value: &T) -> Result<ValidationResult> {
        Ok(ValidationResult::pass("No validation rules applied"))
    }
}

/// Validator that checks for unsafe content in strings
pub struct SafetyValidator {
    pub blocked_patterns: Vec<String>,
}

impl SafetyValidator {
    pub fn new(blocked_patterns: Vec<String>) -> Self {
        Self { blocked_patterns }
    }

    pub fn default() -> Self {
        Self::new(vec![
            "TODO: remove".to_string(),
            "FIXME: security".to_string(),
            "HACK:".to_string(),
        ])
    }
}

impl Validator<String> for SafetyValidator {
    fn validate(&self, value: &String) -> Result<ValidationResult> {
        for pattern in &self.blocked_patterns {
            if value.contains(pattern) {
                return Ok(ValidationResult::fail(
                    format!("Unsafe pattern detected: {}", pattern),
                    Some(format!("Found pattern '{}' in content", pattern)),
                ));
            }
        }
        Ok(ValidationResult::pass("No unsafe patterns detected"))
    }
}

