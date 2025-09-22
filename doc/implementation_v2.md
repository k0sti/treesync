# Implementation Document v2: Treesync

## Critical Changes from v1

This document incorporates lessons learned from the failed v1 implementation.

### 🔴 MANDATORY: Version Lock

**These exact versions MUST be used (from working iroh-automerge example):**

```toml
[dependencies]
# Core - DO NOT CHANGE THESE VERSIONS
automerge = "=0.6.1"
iroh = "=0.91.0"
iroh-blobs = "=0.91.0"

# Supporting libraries - flexible versions
tokio = { version = "1.40", features = ["full"] }
anyhow = "1.0"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
notify = "6.1"
walkdir = "2.5"
clap = { version = "4.5", features = ["derive"] }
```

### 🟡 Pre-Implementation Requirements

1. **Clone and verify reference:**
   ```bash
   git clone https://github.com/n0-computer/iroh-examples
   cd iroh-examples/iroh-automerge
   cargo build
   cargo run
   # MUST compile and run before proceeding
   ```

2. **Generate local API docs:**
   ```bash
   cargo doc --no-deps --open
   # Keep these open during implementation
   ```

## Updated Architecture

### Starting Point: Extend iroh-automerge Example

Instead of implementing from scratch, we'll extend the working example:

```rust
// Start with iroh-automerge's working structure
use iroh::blobs::store::Store;
use iroh::net::{endpoint::Connecting, Endpoint, NodeAddr};
use automerge::{AutoCommit, transaction::Transactable};

// Then add our features incrementally
```

### Modified Data Structures

```rust
// Keep close to iroh-automerge patterns
#[derive(Debug, Clone, Serialize, Deserialize)]
struct FileEntry {
    path: String,
    // Use iroh 0.91 Hash type correctly
    content_hash: iroh::blobs::Hash,
    size: u64,
    modified: u64,
    deleted: bool,
    device_id: String,
}

// Reuse connection patterns from example
struct PeerConnection {
    // Based on iroh-automerge's connection handling
    conn: iroh::net::endpoint::Connection,
    sync_state: automerge::sync::State,
}
```

### Correct API Usage (iroh 0.91)

#### Blob Store Operations

```rust
// CORRECT for iroh 0.91
use iroh::blobs::store::Store;

// Check blob existence
let status = store.entry_status(&hash).await?;
if status.is_complete() {
    // Blob exists and is complete
}

// Import content
let temp_tag = store.import_bytes(bytes, BlobFormat::Raw).await?;
let hash = temp_tag.hash();

// Export content
use iroh::blobs::store::{ExportMode, ReadableStore};
store.export(hash, path, ExportMode::Copy).await?;
```

#### Networking (iroh 0.91)

```rust
// CORRECT connection handling
let endpoint = Endpoint::builder()
    .secret_key(secret_key)
    .bind(0)
    .await?;

// Accept connections
while let Some(incoming) = endpoint.accept().await {
    let conn = incoming.await?; // Note: await directly on Connecting
    let node_id = iroh::net::endpoint::get_remote_node_id(&conn)?;

    // Use connection
    let (send, recv) = conn.accept_bi().await?;
}
```

#### Automerge (0.6.1)

```rust
// CORRECT automerge usage
let mut doc = AutoCommit::new();

// Write operations
use automerge::transaction::Transactable;
doc.put(automerge::ROOT, "key", value)?;

// Save (needs mutable reference)
let bytes = doc.save();

// Sync
let sync_msg = doc.sync()
    .generate_sync_message(&mut sync_state)?;
```

## Implementation Phases (Revised)

### Phase 0: Foundation (Day 1)
- [ ] Fork iroh-automerge example
- [ ] Verify it compiles with exact versions
- [ ] Add basic file entry types
- [ ] Test automerge document with file metadata

### Phase 1: Incremental Features (Days 2-3)
- [ ] Add file system scanning (reuse iroh-automerge's structure)
- [ ] Integrate notify for file watching
- [ ] Add ignore patterns support
- [ ] Test with local changes only

### Phase 2: Sync Logic (Days 4-5)
- [ ] Extend iroh-automerge's sync to handle file entries
- [ ] Add blob transfer for file contents
- [ ] Handle deletion markers
- [ ] Test between two local instances

### Phase 3: CLI Interface (Day 6)
- [ ] Wrap existing functionality in CLI
- [ ] Add init, sync, status commands
- [ ] Progress indicators for transfers

## Testing Strategy

### Incremental Testing
```bash
# After EVERY feature addition
cargo check
cargo test
cargo run -- init test-folder

# Don't accumulate errors - fix immediately
```

### Version Verification
```bash
#!/bin/bash
# verify-versions.sh
cargo tree | grep "iroh " | head -1
cargo tree | grep "iroh-blobs " | head -1
cargo tree | grep "automerge " | head -1

# Output MUST show:
# iroh v0.91.0
# iroh-blobs v0.91.0
# automerge v0.6.1
```

## AI Assistant Instructions

When working with AI assistants on this implementation:

### Initial Context
```
I'm implementing a P2P file sync tool based on iroh-automerge example.
CRITICAL: Use exactly iroh 0.91.0 and automerge 0.6.1 APIs.

Reference implementation:
https://github.com/n0-computer/iroh-examples/tree/main/iroh-automerge

Before suggesting any code:
1. Use Context7 to check iroh 0.91 documentation
2. Verify the API exists in this version
3. Match patterns from iroh-automerge example
```

### For Each Component
```
For [component name]:
1. First show me the iroh-automerge pattern for this
2. Check Context7 for the exact API in iroh 0.91
3. Implement matching the reference style
4. Compile and test before moving on
```

## Common Pitfalls to Avoid

### ❌ DON'T
- Use `SecretKey::try_from_bytes()` - doesn't exist in 0.91
- Use `conn.remote_node_id()` - use `get_remote_node_id(&conn)`
- Use `store.complete()` or `store.has_complete()` - use `entry_status()`
- Implement from scratch - extend the working example

### ✅ DO
- Start with working iroh-automerge code
- Check cargo doc for YOUR versions
- Test compilation after every file
- Keep the architecture simple initially

## Success Metrics

1. **Phase 0 Complete**: Modified iroh-automerge compiles with file types
2. **Phase 1 Complete**: Can scan and hash local files
3. **Phase 2 Complete**: Two instances sync a test file
4. **Phase 3 Complete**: CLI provides user-friendly interface

## Fallback Plan

If version issues persist:
1. Use EXACTLY the iroh-automerge example code
2. Make minimal modifications
3. Document any API uncertainties
4. Consider using iroh 0.15 (older but more stable) with:
   ```toml
   iroh = "0.15"
   iroh-blobs = "0.15"
   automerge = "0.4"
   ```

---

*This v2 implementation guide incorporates hard-learned lessons about Rust crate versioning and breaking API changes.*