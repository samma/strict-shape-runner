# Integration Guide

This document explains how `strict-llm` and `shape-runner` work together, cross-references their concepts, and provides guidance on using the integrated system.

## Overview

The integration layer (`integration/`) bridges two complementary approaches to LLM reliability:

1. **strict-llm**: Provides guardrails and validation focused on code quality, deterministic behavior, and regression testing
2. **shape-runner**: Provides typed LLM interactions with schema validation and automatic retry logic

Together, they enable:
- **Guardrailed Shapes**: Apply additional validation layers to shape outputs
- **Unified Validation**: Combine schema validation (shape-runner) with custom guardrails (integration layer)
- **Enhanced Safety**: Multiple validation passes before accepting LLM outputs

## Concept Mapping

### Validation Approaches

| strict-llm | shape-runner | Integration Layer |
|------------|--------------|-------------------|
| Guardrails (code validation) | Schema validation (type checking) | Custom validators (business rules) |
| Deterministic checks | Retry logic | Input/output validation |
| Regression testing | Type-safe shapes | Validated shape execution |

### Key Concepts

#### From strict-llm

- **Guardrails**: Pre and post-validation checks (see `strict-llm/crates/guardrail_core/`)
- **Validation Matrix**: Checklist of validation requirements (see `strict-llm/docs/validation-matrix.md`)
- **Regression Testing**: Snapshot-based testing for LLM outputs (see `strict-llm/crates/llm_regression/`)

#### From shape-runner

- **Shapes**: Typed LLM interaction patterns (see `shape-runner/src/shape.rs`)
- **Type System**: Schema validation for inputs/outputs (see `shape-runner/src/types.rs`)
- **Retry Logic**: Automatic retry with error feedback (see `shape-runner/src/llm.rs`)

#### Integration Layer

- **GuardrailedShape**: Wrapper that applies validators to shape execution
- **Validators**: Custom validation functions for inputs and outputs
- **ValidationResult**: Structured result of validation checks

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    Integration Layer                         │
│  ┌───────────────────────────────────────────────────────┐  │
│  │         GuardrailedShape Wrapper                      │  │
│  │  ┌──────────────┐         ┌──────────────┐          │  │
│  │  │   Input      │         │   Output      │          │  │
│  │  │ Validators   │         │ Validators    │          │  │
│  │  └──────────────┘         └──────────────┘          │  │
│  └───────────────────────────────────────────────────────┘  │
│                          │                                   │
│                          ▼                                   │
└─────────────────────────────────────────────────────────────┘
                          │
        ┌─────────────────┴─────────────────┐
        │                                   │
        ▼                                   ▼
┌───────────────┐                  ┌──────────────┐
│ shape-runner  │                  │ strict-llm    │
│               │                  │               │
│ • Shapes      │                  │ • Guardrails  │
│ • Schema      │                  │ • Validation  │
│ • Retry       │                  │ • Regression  │
└───────────────┘                  └──────────────┘
```

## Usage Patterns

### Basic Usage

```rust
use integration::GuardrailedShape;
use shape_runner::shape::FeatureDesignInput;

// Connect to ShapeRunner server
let mut guardrailed = GuardrailedShape::connect("http://localhost:50051").await?;

// Add validators
guardrailed = guardrailed
    .with_input_validator(|input_json| {
        // Validate input JSON
        Ok(ValidationResult::pass("Input OK"))
    })
    .with_output_validator(|output_json| {
        // Validate output JSON
        Ok(ValidationResult::pass("Output OK"))
    });

// Execute shape
let input = FeatureDesignInput { /* ... */ };
let output = guardrailed.run_shape("FeatureDesign".to_string(), &input).await?;
```

### Custom Validators

Validators are functions that take JSON strings and return `ValidationResult`:

```rust
use integration::{ValidationResult, Validator};
use serde_json::Value;

// Example: Validate that feature name is not empty
let name_validator = |output_json: &str| -> Result<ValidationResult> {
    let value: Value = serde_json::from_str(output_json)?;
    if let Some(name) = value.get("name").and_then(|v| v.as_str()) {
        if name.trim().is_empty() {
            Ok(ValidationResult::fail(
                "Feature name cannot be empty",
                Some("name field is empty".to_string()),
            ))
        } else {
            Ok(ValidationResult::pass("Name validation passed"))
        }
    } else {
        Ok(ValidationResult::fail("name field missing", None))
    }
};

guardrailed = guardrailed.with_output_validator(name_validator);
```

### Validation Flow

1. **Input Validation**: Validators run on serialized input before shape execution
2. **Shape Execution**: shape-runner handles LLM call, schema validation, and retries
3. **Output Validation**: Validators run on serialized output after shape execution
4. **Error Handling**: Any validation failure stops execution and returns error

## Integration Points

### Where They Overlap

Both systems focus on validation, but at different levels:

- **shape-runner**: Validates structure (schema, types, required fields)
- **strict-llm**: Validates behavior (code quality, deterministic patterns)
- **integration**: Validates business rules (custom logic, safety checks)

### Where They Complement

- **shape-runner** provides the execution engine and type safety
- **strict-llm** provides code-level guardrails and regression testing
- **integration** provides application-level validation and combines both approaches

## Examples

### Example 1: Feature Design with Guardrails

See `integration/examples/guardrailed-feature-design.rs` for a complete example that:
- Validates input (repo_summary not empty)
- Executes FeatureDesign shape
- Validates output (name not empty, risks not empty)

### Example 2: Custom Safety Validator

```rust
use integration::{GuardrailedShape, ValidationResult};

let mut guardrailed = GuardrailedShape::connect(server_addr).await?;

// Add safety validator that blocks unsafe patterns
guardrailed = guardrailed.with_output_validator(|output_json| {
    let blocked = ["TODO: remove", "FIXME: security", "HACK:"];
    for pattern in &blocked {
        if output_json.contains(pattern) {
            return Ok(ValidationResult::fail(
                format!("Unsafe pattern detected: {}", pattern),
                None,
            ));
        }
    }
    Ok(ValidationResult::pass("Safety check passed"))
});
```

## Testing

Integration tests are in `integration/tests/integration_test.rs`. They cover:

- Input validation
- Output validation
- Multiple validators chained together
- Error handling

To run tests:

```bash
cd integration
cargo test
```

Note: Tests require a running ShapeRunner server. If the server is not available, tests are skipped gracefully.

## Extending the Integration

### Adding New Validators

Create validator functions that follow the `Fn(&str) -> Result<ValidationResult>` signature:

```rust
fn my_validator(json: &str) -> Result<ValidationResult> {
    // Parse JSON
    let value: Value = serde_json::from_str(json)?;
    
    // Apply validation logic
    // ...
    
    // Return result
    Ok(ValidationResult::pass("Validation passed"))
}
```

### Integrating with strict-llm Guardrails

The `guardrail_core` crate can be used to run code-level validations:

```rust
use guardrail_core::{GuardrailConfig, ValidationOptions, run_validations};

// Load guardrail config
let config = GuardrailConfig::from_path("guardrail.toml")?;

// Run validations
let report = run_validations(&config, &ValidationOptions::new(workspace_root, "run-1"))?;

// Check report status
if report.summary.status == ReportStatus::Fail {
    // Handle failure
}
```

### Integrating with Regression Testing

The `llm_regression` crate can be used for snapshot-based testing:

```rust
use llm_regression::*;

// Create snapshot of shape output
let snapshot = create_snapshot(&output)?;

// Compare with golden snapshot
let diff = compare_snapshots(&snapshot, &golden)?;
```

## Best Practices

1. **Layer Validation**: Use shape-runner for structure, integration for business rules, strict-llm for code quality
2. **Fail Fast**: Return validation errors immediately - don't proceed with invalid data
3. **Clear Messages**: Provide detailed error messages in `ValidationResult`
4. **Test Validators**: Write unit tests for custom validators
5. **Document Rules**: Document what each validator checks and why

## Related Documentation

- **shape-runner**: See `shape-runner/README.md` for shape definitions and usage
- **strict-llm**: See `strict-llm/docs/` for guardrail documentation
- **Validation Matrix**: See `strict-llm/docs/validation-matrix.md` for validation checklist
- **Quick Start**: See `shape-runner/QUICK_START.md` for setup instructions

## Future Enhancements

Potential areas for expansion:

1. **Guardrail Reports**: Generate guardrail reports for shape executions
2. **Regression Integration**: Automatic snapshot creation for shape outputs
3. **Validator Library**: Pre-built validators for common use cases
4. **Configuration**: TOML/YAML config for validator setup
5. **Metrics**: Track validation pass/fail rates over time

