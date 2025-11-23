# Strict Shape Runner

A unified integration of two complementary approaches to building reliable, trustworthy LLM systems.

## Overview

This repository combines:
- **strict-llm**: Guardrail-focused LLM system with validation and deterministic behavior
- **shape-runner**: gRPC service for typed LLM "shapes" with schema validation and retry logic

Together, they provide a comprehensive solution for building production-ready LLM applications with multiple layers of validation, type safety, and reliability guarantees.

## Key Features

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

### Integration Benefits
- **Guardrailed Shapes**: Apply strict-llm guardrails to shape-runner's type system
- **Unified Validation**: Combine schema validation with behavioral guardrails
- **Enhanced Testing**: Use regression testing with shape-runner's service architecture
- **Type-Safe Guardrails**: Express guardrails as types and schemas

## Quick Start

### Prerequisites

- Rust toolchain (see `strict-llm/rust-toolchain.toml`)
- Protocol Buffers compiler (included in `shape-runner/protoc/`)
- Just command runner (for strict-llm)
- Ollama (optional, for local LLM testing)

### Building

```bash
# Build all projects
cargo build --all

# Build individual projects
cd strict-llm && cargo build --all
cd shape-runner && cargo build --release
cd integration && cargo build
```

### Running Examples

#### Shape Runner with Ollama

1. **Start Ollama** (if not already running):
   ```bash
   ollama pull llama3.2:3b
   ```

2. **Start ShapeRunner server**:
   ```bash
   cd shape-runner
   $env:OLLAMA_MODEL = "llama3.2:3b"
   cargo run --release --bin shape-runner
   ```

3. **Run CLI client** (in another terminal):
   ```bash
   cd shape-runner
   cargo run --release --bin shape-runner-cli -- --input examples/feature-design-input.json
   ```

See `shape-runner/QUICK_START.md` for detailed Ollama setup instructions.

#### Guardrailed Shape Example

```bash
cd integration
cargo run --example guardrailed-feature-design
```

## Project Structure

```
strict-shape-runner/
├── README.md                # This file
├── SNAPSHOT_INFO.md         # Snapshot and integration information
├── INTEGRATION.md           # Integration guide and cross-references
├── Cargo.toml               # Unified workspace configuration
│
├── strict-llm/              # Guardrail-focused LLM system
│   ├── crates/
│   │   ├── guardrail_core/  # Core guardrail logic
│   │   ├── guardrail_cli/   # CLI tools
│   │   ├── llm_regression/  # Regression tests
│   │   └── ...
│   └── docs/                # Documentation
│
├── shape-runner/            # Type-safe LLM shapes service
│   ├── src/                 # Source code
│   ├── proto/               # Protocol definitions
│   └── examples/            # Example inputs
│
└── integration/             # Integration layer
    ├── src/                 # Integration code
    ├── examples/            # Integration examples
    └── tests/               # Integration tests
```

## Documentation

- **[SNAPSHOT_INFO.md](SNAPSHOT_INFO.md)**: Overview of source repositories and integration opportunities
- **[INTEGRATION.md](INTEGRATION.md)**: Detailed integration guide and cross-references
- **[shape-runner/README.md](shape-runner/README.md)**: ShapeRunner documentation
- **[shape-runner/QUICK_START.md](shape-runner/QUICK_START.md)**: Quick start guide for ShapeRunner
- **[strict-llm/docs/](strict-llm/docs/)**: strict-llm documentation

## Integration Goals

This project aims to:

1. **Combine Validation Approaches**: Merge schema validation (shape-runner) with behavioral guardrails (strict-llm)
2. **Enable Regression Testing**: Apply snapshot-based testing to shape outputs
3. **Provide Unified API**: Single interface for guardrailed shape execution
4. **Demonstrate Patterns**: Show how to build reliable LLM systems

## Development

### Running Tests

```bash
# Test all projects
cargo test --all

# Test integration specifically
cd integration && cargo test
```

### Adding New Shapes with Guardrails

See `integration/examples/` for examples of how to wrap shapes with guardrails.

## License

Refer to individual project licenses in their respective directories:
- `strict-llm/` - See original repository
- `shape-runner/` - See original repository

## Source Repositories

- **strict-llm**: https://github.com/samma/strict-llm
- **shape-runner**: https://github.com/samma/shape-runner

## Contributing

This is an integration snapshot. For updates to the original projects, visit their respective repositories.

