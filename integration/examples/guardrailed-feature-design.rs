use anyhow::Result;
use integration::{GuardrailedShape, ValidationResult};
use serde_json::Value;
use shape_runner::shape::FeatureDesignInput;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<()> {
    println!("Guardrailed Shape Example: FeatureDesign");
    println!("========================================\n");

    // Connect to ShapeRunner server
    let server_addr = std::env::var("SHAPE_RUNNER_SERVER")
        .unwrap_or_else(|_| "http://localhost:50051".to_string());

    println!("Connecting to ShapeRunner server at {}...", server_addr);
    let mut guardrailed = GuardrailedShape::connect(server_addr).await?;
    println!("Connected!\n");

    // Add input validator: check that repo_summary is not empty
    guardrailed = guardrailed.with_input_validator(|input_json| {
        let value: Value = serde_json::from_str(input_json)?;
        if let Some(repo_summary) = value.get("repo_summary").and_then(|v| v.as_str()) {
            if repo_summary.trim().is_empty() {
                Ok(ValidationResult::fail(
                    "repo_summary cannot be empty",
                    Some("Input validation: repo_summary field is empty".to_string()),
                ))
            } else {
                Ok(ValidationResult::pass("Input validation passed"))
            }
        } else {
            Ok(ValidationResult::fail(
                "repo_summary field missing",
                Some("Input validation: repo_summary field not found".to_string()),
            ))
        }
    });

    // Add output validator: check that the feature name is not empty
    guardrailed = guardrailed.with_output_validator(|output_json| {
        let value: Value = serde_json::from_str(output_json)?;
        if let Some(name) = value.get("name").and_then(|v| v.as_str()) {
            if name.trim().is_empty() {
                Ok(ValidationResult::fail(
                    "Feature name cannot be empty",
                    Some("Output validation: name field is empty".to_string()),
                ))
            } else if name.len() < 3 {
                Ok(ValidationResult::fail(
                    "Feature name too short",
                    Some(format!(
                        "Output validation: name '{}' is too short (minimum 3 characters)",
                        name
                    )),
                ))
            } else {
                Ok(ValidationResult::pass("Output validation passed"))
            }
        } else {
            Ok(ValidationResult::fail(
                "name field missing in output",
                Some("Output validation: name field not found".to_string()),
            ))
        }
    });

    // Add output validator: check that risks array is not empty
    guardrailed = guardrailed.with_output_validator(|output_json| {
        let value: Value = serde_json::from_str(output_json)?;
        if let Some(risks) = value.get("risks").and_then(|v| v.as_array()) {
            if risks.is_empty() {
                Ok(ValidationResult::fail(
                    "Risks array cannot be empty",
                    Some("Output validation: risks array is empty".to_string()),
                ))
            } else {
                Ok(ValidationResult::pass("Risks validation passed"))
            }
        } else {
            Ok(ValidationResult::fail(
                "risks field missing or not an array",
                Some("Output validation: risks field not found or invalid".to_string()),
            ))
        }
    });

    // Prepare input
    let input = FeatureDesignInput {
        repo_summary: "A web application for managing tasks with PostgreSQL backend and WebSocket support".to_string(),
        constraints: vec![
            "Use PostgreSQL".to_string(),
            "Use WebSockets for real-time updates".to_string(),
            "Follow REST API conventions".to_string(),
        ],
    };

    println!("Input:");
    println!("  Repo Summary: {}", input.repo_summary);
    println!("  Constraints: {:?}\n", input.constraints);

    println!("Executing FeatureDesign shape with guardrails...\n");

    // Execute with timeout
    let timeout = Duration::from_secs(60);
    match guardrailed
        .run_shape_with_timeout("FeatureDesign".to_string(), &input, timeout)
        .await
    {
        Ok(output) => {
            println!("✅ Success! Output:");
            println!("  Feature Name: {}", output.name);
            println!("  Components: {}", output.components.len());
            println!("  Risks: {}", output.risks.len());
            println!("\nRationale (first 200 chars):");
            let rationale_preview = if output.rationale.len() > 200 {
                format!("{}...", &output.rationale[..200])
            } else {
                output.rationale.clone()
            };
            println!("  {}", rationale_preview);
        }
        Err(e) => {
            eprintln!("❌ Error: {}", e);
            std::process::exit(1);
        }
    }

    Ok(())
}

