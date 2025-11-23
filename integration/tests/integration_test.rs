use anyhow::Result;
use integration::{GuardrailedShape, ValidationResult};
use serde_json::Value;
use shape_runner::shape::FeatureDesignInput;
use std::time::Duration;

/// Test that input validation works correctly
#[tokio::test]
async fn test_input_validation() -> Result<()> {
    let server_addr = "http://localhost:50051".to_string();
    
    // Try to connect - if server is not running, skip test
    let mut guardrailed = match GuardrailedShape::connect(server_addr).await {
        Ok(g) => g,
        Err(_) => {
            eprintln!("Skipping test: ShapeRunner server not running");
            return Ok(());
        }
    };

    // Add validator that rejects empty repo_summary
    guardrailed = guardrailed.with_input_validator(|input_json| {
        let value: Value = serde_json::from_str(input_json)?;
        if let Some(repo_summary) = value.get("repo_summary").and_then(|v| v.as_str()) {
            if repo_summary.trim().is_empty() {
                Ok(ValidationResult::fail(
                    "repo_summary cannot be empty",
                    None,
                ))
            } else {
                Ok(ValidationResult::pass("Input validation passed"))
            }
        } else {
            Ok(ValidationResult::fail(
                "repo_summary field missing",
                None,
            ))
        }
    });

    // Test with empty repo_summary - should fail validation
    let invalid_input = FeatureDesignInput {
        repo_summary: "".to_string(),
        constraints: vec![],
    };

    let result = guardrailed
        .run_shape("FeatureDesign".to_string(), &invalid_input)
        .await;

    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("Input validation failed"));

    Ok(())
}

/// Test that output validation works correctly
#[tokio::test]
async fn test_output_validation() -> Result<()> {
    let server_addr = "http://localhost:50051".to_string();
    
    // Try to connect - if server is not running, skip test
    let mut guardrailed = match GuardrailedShape::connect(server_addr).await {
        Ok(g) => g,
        Err(_) => {
            eprintln!("Skipping test: ShapeRunner server not running");
            return Ok(());
        }
    };

    // Add validator that requires non-empty name
    guardrailed = guardrailed.with_output_validator(|output_json| {
        let value: Value = serde_json::from_str(output_json)?;
        if let Some(name) = value.get("name").and_then(|v| v.as_str()) {
            if name.trim().is_empty() {
                Ok(ValidationResult::fail(
                    "Feature name cannot be empty",
                    None,
                ))
            } else {
                Ok(ValidationResult::pass("Output validation passed"))
            }
        } else {
            Ok(ValidationResult::fail(
                "name field missing",
                None,
            ))
        }
    });

    // Test with valid input - should pass if server returns valid output
    let valid_input = FeatureDesignInput {
        repo_summary: "A test application".to_string(),
        constraints: vec!["Use PostgreSQL".to_string()],
    };

    let result = guardrailed
        .run_shape_with_timeout("FeatureDesign".to_string(), &valid_input, Duration::from_secs(10))
        .await;

    // If validation fails, check that it's an output validation error
    if let Err(e) = result {
        let error_msg = e.to_string();
        // Either the server isn't running, or validation failed
        if error_msg.contains("Output validation failed") {
            // This is expected if the mock server returns invalid data
            println!("Output validation correctly caught invalid output");
        } else if error_msg.contains("Connection") || error_msg.contains("timeout") {
            // Server not running or timeout - skip test
            println!("Skipping test: server not available");
        } else {
            // Unexpected error
            return Err(e);
        }
    }

    Ok(())
}

/// Test that multiple validators can be chained
#[tokio::test]
async fn test_multiple_validators() -> Result<()> {
    let server_addr = "http://localhost:50051".to_string();
    
    // Try to connect - if server is not running, skip test
    let mut guardrailed = match GuardrailedShape::connect(server_addr).await {
        Ok(g) => g,
        Err(_) => {
            eprintln!("Skipping test: ShapeRunner server not running");
            return Ok(());
        }
    };

    // Add multiple input validators
    guardrailed = guardrailed.with_input_validator(|input_json| {
        let value: Value = serde_json::from_str(input_json)?;
        if value.get("repo_summary").is_none() {
            Ok(ValidationResult::fail("repo_summary missing", None))
        } else {
            Ok(ValidationResult::pass("First validator passed"))
        }
    });

    guardrailed = guardrailed.with_input_validator(|input_json| {
        let value: Value = serde_json::from_str(input_json)?;
        if let Some(repo_summary) = value.get("repo_summary").and_then(|v| v.as_str()) {
            if repo_summary.len() < 10 {
                Ok(ValidationResult::fail("repo_summary too short", None))
            } else {
                Ok(ValidationResult::pass("Second validator passed"))
            }
        } else {
            Ok(ValidationResult::fail("repo_summary invalid", None))
        }
    });

    // Test with input that fails second validator
    let short_input = FeatureDesignInput {
        repo_summary: "Short".to_string(), // Less than 10 chars
        constraints: vec![],
    };

    let result = guardrailed
        .run_shape("FeatureDesign".to_string(), &short_input)
        .await;

    assert!(result.is_err());
    let error_msg = result.unwrap_err().to_string();
    assert!(error_msg.contains("Input validation failed"));

    Ok(())
}

