# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Treesync is a peer-to-peer file synchronization tool using:
- **iroh** (0.91.0) for P2P networking and content-addressed storage
- **Automerge** (0.6.1) for CRDTs
- **BLAKE3** for content hashing

## Critical Version Requirements

**MANDATORY: These exact versions must be used:**
```toml
[dependencies]
automerge = "=0.6.1"
iroh = "=0.91.0"
iroh-blobs = "=0.91.0"
```

## Commands

Since this is a new Rust project, initial setup commands:
```bash
# Initialize Cargo project (if not done)
cargo init

# Build the project
cargo build

# Run tests
cargo test

# Generate and view API docs for dependencies
cargo doc --no-deps --open

# Check compilation without building
cargo check

# Format code
cargo fmt

# Lint code
cargo clippy
```

## Architecture

The project follows a modified implementation based on the iroh-automerge example. Key components:

1. **Sync Engine**: Handles Automerge document syncing for metadata
2. **Blob Store**: Uses iroh-blobs for content-addressed file storage
3. **P2P Networking**: iroh Endpoint for peer connections
4. **File Watching**: notify crate for filesystem monitoring

## Implementation Approach

**IMPORTANT**: This project extends the working iroh-automerge example rather than implementing from scratch. Reference implementation: https://github.com/n0-computer/iroh-examples/tree/main/iroh-automerge

## API Usage Patterns

### iroh 0.91 Specific APIs
```rust
// Blob store - use entry_status() not has_complete()
let status = store.entry_status(&hash).await?;

// Connection handling - use get_remote_node_id()
let node_id = iroh::net::endpoint::get_remote_node_id(&conn)?;

// Import content
let temp_tag = store.import_bytes(bytes, BlobFormat::Raw).await?;
```

### Automerge 0.6.1 Patterns
```rust
// Use AutoCommit and Transactable trait
use automerge::{AutoCommit, transaction::Transactable};
doc.put(automerge::ROOT, "key", value)?;
```

## Development Workflow

1. **Before implementing**: Verify iroh-automerge example compiles
2. **During development**: Test compilation after every component
3. **Use Context7**: When checking iroh APIs, always specify version 0.91
4. **Incremental approach**: Extend working code rather than replacing

## Project Structure

```
treesync-vibe2/
├── doc/
│   ├── design.md           # User experience and architecture
│   ├── implementation_v2.md # Technical implementation details
│   └── references.md       # External resources
└── .treesync/             # Runtime data (when implemented)
    ├── config.toml
    ├── blobs/
    ├── document
    └── keys/
```

## Known Pitfalls

- Don't use `SecretKey::try_from_bytes()` - doesn't exist in 0.91
- Don't use `conn.remote_node_id()` - use `get_remote_node_id(&conn)`
- Don't use `store.complete()` - use `entry_status()`
- Always match patterns from the iroh-automerge example