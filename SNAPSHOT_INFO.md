# Snapshot Information

## Overview

This repository is a combined snapshot of two separate projects focused on building reliable, trustworthy LLM systems.

## Source Repositories

### strict-llm
- **URL**: https://github.com/samma/strict-llm
- **Description**: An LLM you can trust - focused on guardrails, validation, and deterministic behavior
- **Date Cloned**: November 23, 2025
- **Location in this repo**: `strict-llm/`

### shape-runner
- **URL**: https://github.com/samma/shape-runner
- **Description**: A gRPC service for executing typed LLM "shapes" with validation and retry logic
- **Date Cloned**: November 23, 2025
- **Location in this repo**: `shape-runner/`

## Purpose

This combined snapshot enables exploration of:
1. How guardrail systems can be integrated with typed LLM interactions
2. Different approaches to ensuring LLM reliability
3. Patterns for testing and validating AI systems
4. Building contracts and types for AI interactions

## Key Concepts

### From strict-llm
- **Guardrails**: Pre and post-validation of LLM interactions
- **Deterministic Behavior**: Ensuring consistent, reproducible results
- **Regression Testing**: Snapshot-based testing for LLM outputs
- **Safety**: Multiple layers of validation and error handling

### From shape-runner
- **Shapes**: Typed, validated LLM interaction patterns
- **Type System**: Schema validation for inputs and outputs
- **Retry Logic**: Automatic retry with error feedback
- **gRPC Service**: Service-oriented architecture for LLM interactions

## Integration Opportunities

Potential areas for combining these approaches:

1. **Guardrailed Shapes**: Apply strict-llm guardrails to shape-runner's type system
2. **Unified Validation**: Combine schema validation with behavioral guardrails
3. **Enhanced Testing**: Use regression testing from strict-llm with shape-runner's service architecture
4. **Service Mesh**: Build a distributed system with multiple validated LLM shapes
5. **Type-Safe Guardrails**: Express guardrails as types and schemas

## Repository State

- **Git initialized**: Yes
- **Initial commit**: Yes (25af636)
- **Files tracked**: 84 files, 8102 lines of code
- **Build artifacts excluded**: Yes (via .gitignore)

## Next Steps

Potential development paths:

1. **Analyze Overlap**: Identify common patterns and abstractions
2. **Create Bridge**: Build integration layer between projects
3. **Unified API**: Design combined API leveraging both approaches
4. **Documentation**: Cross-reference concepts between projects
5. **Examples**: Build integration examples showing combined usage

## Development Setup

### Prerequisites
- Rust toolchain (see `strict-llm/rust-toolchain.toml`)
- Protocol Buffers compiler (included in `shape-runner/protoc/`)
- Just command runner (for strict-llm)
- Cargo (Rust package manager)

### Building Both Projects

```bash
# Build strict-llm
cd strict-llm
cargo build --all
just test

# Build shape-runner
cd ../shape-runner
cargo build
cargo test
```

### Running Examples

```bash
# Run shape-runner server
cd shape-runner
cargo run

# In another terminal, run CLI
cd shape-runner
cargo run --bin shape-runner-cli -- --input examples/feature-design-input.json

# Run mock LLM server for testing
cargo run --bin mock-llm-server
```

## File Structure Summary

```
strict-shape-runner/
├── .git/                    # Git repository
├── .gitignore               # Combined ignore rules
├── README.md                # Main documentation
├── SNAPSHOT_INFO.md         # This file
│
├── strict-llm/              # Guardrail-focused LLM system
│   ├── crates/              # Rust crates
│   │   ├── core_game/       # Game logic example
│   │   ├── game_runner/     # Game execution
│   │   ├── guardrail_cli/   # CLI tools
│   │   ├── guardrail_core/  # Core guardrail logic
│   │   └── llm_regression/  # Regression tests
│   ├── docs/                # Documentation
│   ├── examples/            # Example systems
│   ├── scripts/             # Build and validation scripts
│   └── tools/               # Additional tooling
│
└── shape-runner/            # Type-safe LLM shapes service
    ├── src/                 # Source code
    │   ├── bin/             # Executables (CLI, mock server)
    │   ├── client.rs        # gRPC client
    │   ├── shape.rs         # Shape definitions
    │   └── types.rs         # Type system
    ├── proto/               # Protocol definitions
    └── examples/            # Example inputs
```

## Maintenance

This is a snapshot repository. For updates to the original projects:
- **strict-llm**: Visit https://github.com/samma/strict-llm
- **shape-runner**: Visit https://github.com/samma/shape-runner

To update this snapshot:
```bash
# Pull latest changes from originals
cd strict-llm
git pull origin master

cd ../shape-runner
git pull origin master

# Commit updates
cd ..
git add .
git commit -m "Update snapshot to latest versions"
```

## License

Refer to individual project licenses in their respective directories:
- `strict-llm/` - See original repository
- `shape-runner/` - See original repository

## Contact

For questions about:
- **strict-llm**: See https://github.com/samma/strict-llm
- **shape-runner**: See https://github.com/samma/shape-runner
- **This integration**: [Add contact info if maintaining separately]


