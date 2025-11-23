# Strict Shape Runner

A combined snapshot repository integrating:
- **strict-llm**: An LLM you can trust with guardrails and validation
- **shape-runner**: A gRPC service for executing typed LLM shapes with validation

## Repository Structure

This repository contains snapshots of two separate projects:

```
strict-shape-runner/
├── strict-llm/          # LLM guardrail system
│   ├── crates/
│   │   ├── core_game/        # Core game logic
│   │   ├── game_runner/      # Game execution
│   │   ├── guardrail_cli/    # CLI for guardrails
│   │   ├── guardrail_core/   # Core guardrail logic
│   │   └── llm_regression/   # Regression tests
│   ├── docs/                 # Documentation
│   ├── examples/             # Example systems
│   ├── scripts/              # Build scripts
│   ├── tools/                # Tooling
│   └── web/                  # Web interface
│
├── shape-runner/        # gRPC shape execution service
│   ├── src/
│   │   ├── bin/
│   │   │   ├── mock-llm-server.rs
│   │   │   └── shape-runner-cli.rs
│   │   ├── client.rs         # gRPC client
│   │   ├── codec.rs          # Serialization
│   │   ├── llm.rs            # LLM client
│   │   ├── main.rs           # Server
│   │   ├── shape.rs          # Shape definitions
│   │   └── types.rs          # Type system
│   ├── proto/                # Protocol definitions
│   ├── examples/             # Example inputs
│   └── target/               # Build artifacts
│
└── README.md            # This file
```

## Projects Overview

### strict-llm

An LLM system with guardrails designed to ensure:
- Deterministic behavior
- Validation of outputs
- Regression testing
- Safe AI interactions

Key features:
- Rust-based core game logic
- Guardrail CLI for validation
- Comprehensive test suite
- WASM build support

### shape-runner

A gRPC service that executes "shapes" - typed, validated LLM interactions:
- Input/output schema validation
- Automatic retry with error feedback
- Multiple codec support (JSON, MessagePack)
- Mock LLM server for testing

Key features:
- Type-safe LLM interactions
- Validation and retry logic
- CLI tool for testing
- Protocol buffer definitions

## Purpose

This repository serves as a snapshot combining two approaches to reliable LLM systems:
1. **strict-llm**: Focus on guardrails and validation at the application level
2. **shape-runner**: Focus on typed, validated interactions at the service level

The combination enables exploration of:
- How to integrate guardrails with typed LLM shapes
- Building reliable AI systems with strong contracts
- Testing strategies for LLM-powered applications

## Development

Each project maintains its own build system:

### strict-llm
```bash
cd strict-llm
cargo build
just test  # Uses Justfile
```

### shape-runner
```bash
cd shape-runner
cargo build
cargo run  # Start server
cargo run --bin shape-runner-cli -- --input examples/feature-design-input.json
```

## Future Integration Plans

Potential integration opportunities:
- Apply strict-llm guardrails to shape-runner outputs
- Use shape-runner's type system with strict-llm's validation
- Combine testing approaches from both projects
- Build a unified service with both guarantees

## Snapshot Information

- **Date Created**: November 23, 2025
- **strict-llm Source**: https://github.com/samma/strict-llm
- **shape-runner Source**: https://github.com/samma/shape-runner
- **Purpose**: Combined exploration of reliable LLM systems

## License

Refer to individual project licenses in their respective directories.

## Contributing

This is a snapshot repository for exploration. For contributions:
- For strict-llm features: Visit the original repository
- For shape-runner features: Visit the original repository
- For integration ideas: Create issues in this repository (if maintained separately)

