# TreeSync Current State & Next Steps

## Current Implementation Status

### ✅ What's Working
- **Node Identity**: Persistent node IDs across sessions
- **Basic Networking**: Nodes can connect via direct addresses
- **Automerge Integration**: Metadata syncs between nodes
- **File Watching**: Detects local file changes
- **Blob Storage**: Content-addressed file storage works
- **Discovery Mechanisms**: mDNS, DHT, and DNS discovery enabled

### ❌ What's Not Working
- **File Sync**: Files don't actually sync between nodes (metadata syncs but blobs don't transfer)
- **Namespace Discovery**: Nodes can't automatically find peers in same namespace
- **Blob Transfer**: Blob protocol exists but doesn't properly coordinate with metadata sync

### ⚠️ Known Issues
- Complex coordination between three separate systems
- Race conditions in sync timing
- No proper error recovery
- Messy code structure from incremental fixes

## Root Cause Analysis

The main issue is architectural: we have three loosely coupled systems that need tight coordination:

1. **Automerge** syncs file metadata (path, hash, size)
2. **Blob Store** stores actual file content
3. **Blob Protocol** should transfer blobs between peers

These systems sync independently without proper orchestration, leading to partial syncs.

## Recommended Path Forward

### Option 1: Fix Current Implementation (Quick)
**Time: 1-2 days**
1. Debug why blob transfer fails after metadata sync
2. Add proper coordination between Automerge and blob sync
3. Fix the sync_with_peers function to properly request missing blobs
4. Add retry logic for failed transfers

### Option 2: Modular Refactor (Recommended)
**Time: 1 week**
1. Implement modular architecture as designed in `doc/modular_design.md`
2. Start with core identity and namespace modules
3. Build proper sync coordinator from ground up
4. Add comprehensive tests for each module

### Option 3: Simplify First (Pragmatic)
**Time: 2-3 days**
1. Strip out discovery features temporarily
2. Focus on reliable 2-node direct connection sync
3. Get basic file sync working reliably
4. Then add discovery and multi-peer support

## Immediate Next Steps

If continuing with current code:
```bash
# Test basic sync without discovery
cd tests/scripts
./test_simple_workflow.sh

# Debug blob transfer
RUST_LOG=debug cargo run --release -- sync test1
```

If refactoring:
```bash
# Start module structure
mkdir -p src/{core,network,storage,sync,watcher}
# Move code to appropriate modules
# Implement interfaces defined in modular_design.md
```

## Key Technical Decisions Needed

1. **Sync Strategy**: Push-based, pull-based, or bidirectional?
2. **Blob Transfer**: Use existing iroh-blobs protocol or custom?
3. **Discovery**: Implement custom namespace rendezvous or wait for iroh updates?
4. **Conflict Resolution**: Last-write-wins or more sophisticated CRDT approach?

## Testing Focus Areas

1. **Unit Tests**: Each module in isolation
2. **Integration Tests**: Two-node sync scenarios
3. **Stress Tests**: Large files, many files, concurrent changes
4. **Network Tests**: Disconnections, reconnections, NAT traversal

## Success Criteria

A working implementation should:
1. ✅ Sync files bidirectionally between two nodes
2. ✅ Handle concurrent modifications
3. ✅ Recover from network interruptions
4. ✅ Support 3+ nodes in same namespace
5. ✅ Automatically discover peers on local network
6. ✅ Work across NAT (via relay if needed)