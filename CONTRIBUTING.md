# Contributing to tpt-koinon

Thanks for your interest in contributing! This guide covers the basics.

## Prerequisites

| Tool | Version | Purpose |
|------|---------|---------|
| Rust | 1.97+ (stable) | Core protocol crates |
| Go | 1.26+ | Control-plane API |
| Node.js | 22+ | TypeScript SDK & dashboard |

Windows contributors: install [MSYS2 MinGW](https://www.msys2.org/) and add it to PATH for `dlltool` (required by some Rust crate build scripts).

## Building

```bash
# Rust workspace
cargo build --workspace

# Go API
cd control-plane && go build ./...

# TypeScript SDK
cd sdk && npm install && npm run build

# Dashboard
cd dashboard && npm install
```

Or use the one-command dev script:

```bash
./scripts/dev.sh
```

## Running Tests

```bash
# Rust (42+ tests across crates)
cargo test --workspace

# TypeScript SDK
cd sdk && npm test

# Go
cd control-plane && go test -v ./...
```

## Code Style

### Rust

- `cargo clippy --workspace -- -D warnings` must pass with zero warnings.
- `cargo fmt --all -- --check` must pass. Run `cargo fmt` to fix.

### Go

- `go vet ./...` must pass.
- Follow standard Go conventions (`gofmt`).

### TypeScript

- ESLint must pass (`cd sdk && npm run lint`).
- Prettier formatting is recommended.

## Pre-commit Hook

Install the pre-commit hook to catch issues before they reach CI:

```bash
cp scripts/pre-commit.sh .git/hooks/pre-commit
chmod +x .git/hooks/pre-commit
```

This runs `cargo clippy`, `go vet`, and a file-size guard on every commit.

## Pull Request Process

1. Fork the repo and create a feature branch from `master`.
2. Make your changes, keeping commits focused and well-described.
3. Ensure all CI checks pass (Rust, Go, TypeScript workflows).
4. Open a PR against `master` with a clear description of what changed and why.
5. A maintainer will review. Address feedback promptly.

### PR Title Convention

Use prefixes that match the change type:

- `feat:` new feature or capability
- `fix:` bug fix
- `refactor:` code restructure with no behavior change
- `test:` add or update tests
- `docs:` documentation only
- `ci:` CI/workflow changes
- `chore:` build, tooling, or dependency updates

## Project Layout

```
tpt-koinon/
├── crates/                Rust workspace crates
│   ├── koinon-core/       Core types (Koin, Mandate, Transaction)
│   ├── koinon-ledger/     Append-only transaction DAG
│   ├── koinon-mandate/    Delegation chains, RBAC
│   ├── koinon-settlement/ Escrow, streaming, direct transfer
│   ├── koinon-negotiation/ RFP, proposals, reputation, knowledge base
│   ├── koinon-persistence/ Storage backends
│   ├── koinon-fiat/       Fiat bridge types
│   └── koinon-cli/        Rust CLI binary
├── control-plane/         Go REST API
├── sdk/                   TypeScript SDK
├── dashboard/             React + Vite dashboard
├── scripts/               Dev & seed scripts
└── settlement/telos/      Telos formal specs
```

## Reporting Issues

Open an issue on GitHub. Include:

- What you expected vs. what happened.
- Steps to reproduce.
- Rust/Go/Node versions.

## License

By contributing, you agree that your contributions will be licensed under the same license as the project (MIT OR Apache-2.0).
