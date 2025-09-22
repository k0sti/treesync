# TreeSync Modular Design

## Overview

TreeSync will be refactored into a modular architecture with clear separation of concerns and well-defined interfaces between components.

## Module Structure

```
src/
├── core/
│   ├── mod.rs           # Core module exports
│   ├── identity.rs      # Node identity management
│   ├── namespace.rs     # Namespace management
│   └── types.rs         # Core types and traits
│
├── network/
│   ├── mod.rs           # Network module exports
│   ├── endpoint.rs      # Iroh endpoint management
│   ├── connection.rs    # Peer connection handling
│   ├── discovery.rs     # Peer discovery
│   └── protocol.rs      # Protocol handlers
│
├── storage/
│   ├── mod.rs           # Storage module exports
│   ├── blob_store.rs    # Content-addressed storage
│   ├── metadata.rs      # CRDT document storage
│   └── file_store.rs    # File system interface
│
├── sync/
│   ├── mod.rs           # Sync module exports
│   ├── metadata_sync.rs # Automerge synchronization
│   ├── blob_sync.rs     # Blob transfer
│   └── coordinator.rs   # Sync orchestration
│
├── watcher/
│   ├── mod.rs           # Watcher module exports
│   └── file_watcher.rs  # File system monitoring
│
├── config/
│   ├── mod.rs           # Config module exports
│   └── settings.rs      # Configuration management
│
└── main.rs              # CLI and application entry point
```

## Component Interfaces

### Core Module

```rust
// identity.rs
pub struct Identity {
    secret_key: SecretKey,
    node_id: NodeId,
}

impl Identity {
    pub async fn load_or_create(path: &Path) -> Result<Self>;
    pub fn node_id(&self) -> NodeId;
    pub fn secret_key(&self) -> &SecretKey;
}

// namespace.rs
pub struct Namespace {
    key: [u8; 32],
    name: String,
}

impl Namespace {
    pub fn new(name: &str) -> Self;
    pub fn from_key(key: [u8; 32]) -> Self;
    pub fn key(&self) -> &[u8; 32];
}
```

### Network Module

```rust
// connection.rs
pub struct ConnectionManager {
    endpoint: Endpoint,
    connections: HashMap<NodeId, Connection>,
}

impl ConnectionManager {
    pub async fn new(identity: Identity) -> Result<Self>;
    pub async fn connect(&mut self, peer: NodeAddr) -> Result<Connection>;
    pub fn get_connection(&self, peer: NodeId) -> Option<&Connection>;
    pub async fn accept_connections(&mut self) -> Result<()>;
}

// discovery.rs
pub struct DiscoveryService {
    namespace: Namespace,
    found_peers: Arc<Mutex<Vec<NodeId>>>,
}

impl DiscoveryService {
    pub fn new(namespace: Namespace) -> Self;
    pub async fn start(&self) -> Result<()>;
    pub async fn announce(&self, node_id: NodeId) -> Result<()>;
    pub fn get_peers(&self) -> Vec<NodeId>;
}
```

### Storage Module

```rust
// blob_store.rs
pub struct BlobStore {
    store: Store,
}

impl BlobStore {
    pub async fn new(path: &Path) -> Result<Self>;
    pub async fn import(&self, data: &[u8]) -> Result<Hash>;
    pub async fn export(&self, hash: Hash) -> Result<Vec<u8>>;
    pub async fn has(&self, hash: Hash) -> bool;
}

// metadata.rs
pub struct MetadataStore {
    doc: Arc<Mutex<Automerge>>,
}

impl MetadataStore {
    pub fn new() -> Self;
    pub async fn update_file(&mut self, file: FileEntry) -> Result<()>;
    pub async fn get_files(&self) -> HashMap<String, FileEntry>;
    pub async fn merge(&mut self, other: &Automerge) -> Result<()>;
}
```

### Sync Module

```rust
// coordinator.rs
pub struct SyncCoordinator {
    metadata_sync: MetadataSync,
    blob_sync: BlobSync,
    connections: Arc<ConnectionManager>,
}

impl SyncCoordinator {
    pub fn new(/* deps */) -> Self;
    pub async fn sync_with_peer(&self, peer: NodeId) -> Result<()>;
    pub async fn handle_file_change(&self, change: FileChange) -> Result<()>;
    pub async fn periodic_sync(&self) -> Result<()>;
}
```

## Communication Patterns

### Event System

```rust
pub enum SyncEvent {
    PeerConnected(NodeId),
    PeerDisconnected(NodeId),
    FileChanged(FileChange),
    MetadataUpdated,
    BlobReceived(Hash),
}

pub struct EventBus {
    subscribers: HashMap<EventType, Vec<Sender<SyncEvent>>>,
}
```

### Channel-Based Communication

- Use `tokio::sync::mpsc` for component communication
- Each component has its own event channel
- Coordinator subscribes to relevant events

## Testing Strategy

### Unit Tests

Each module will have comprehensive unit tests:

```rust
// src/core/identity_test.rs
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_identity_persistence() {
        // Test that identity persists across loads
    }
}
```

### Integration Tests

```rust
// tests/integration/sync_test.rs
#[tokio::test]
async fn test_two_node_sync() {
    // Set up two nodes
    // Connect them
    // Create file on node1
    // Verify sync to node2
}
```

## Migration Plan

### Phase 1: Core Infrastructure (Week 1)
1. Implement Identity management
2. Implement Namespace handling
3. Set up basic module structure

### Phase 2: Network Layer (Week 1-2)
1. Refactor connection management
2. Implement discovery service
3. Clean up protocol handlers

### Phase 3: Storage Layer (Week 2)
1. Refactor blob store
2. Separate metadata store
3. Clean file store interface

### Phase 4: Sync Coordination (Week 2-3)
1. Implement sync coordinator
2. Refactor sync logic
3. Add proper error handling

### Phase 5: Testing & Polish (Week 3-4)
1. Add comprehensive tests
2. Performance optimization
3. Documentation

## Benefits of This Design

1. **Testability**: Each component can be tested in isolation
2. **Maintainability**: Clear boundaries make changes easier
3. **Scalability**: Easy to add new features or protocols
4. **Debuggability**: Problems can be isolated to specific modules
5. **Reusability**: Components can be used in other projects

## Next Steps

1. Create module structure
2. Move existing code into appropriate modules
3. Define clear interfaces
4. Add tests for each module
5. Refactor main.rs to use new structure