# Lessons Learned from TreeSync Implementation

## What Went Wrong

### 1. **Lack of Modular Design**
- Started with monolithic `SyncEngine` that tried to do everything
- Mixed concerns: networking, file watching, storage, and synchronization
- Made debugging and testing individual components difficult

### 2. **Complex Coordination Between Systems**
- Three separate systems (Automerge, Blob Store, Protocol handlers) without clear coordination
- Race conditions between metadata sync and blob transfer
- No clear separation between connection management and data synchronization

### 3. **Incremental Fixes Created Technical Debt**
- Each fix added more complexity without refactoring
- Discovery mechanisms bolted on rather than integrated
- Config changes made ad-hoc without considering overall structure

### 4. **Testing Strategy Issues**
- Shell scripts scattered in root directory
- No unit tests for individual components
- Integration tests trying to test everything at once
- Hard to isolate and debug specific failures

## What We Learned

### 1. **Iroh 0.91 API Specifics**
- `SecretKey::generate()` requires RNG parameter
- `get_remote_node_id(&conn)` instead of `conn.remote_node_id()`
- Discovery helps find addresses but doesn't provide namespace rendezvous
- Endpoint builder pattern for configuration

### 2. **Synchronization Challenges**
- Need clear separation between metadata sync (CRDT) and content sync (blobs)
- Must handle bidirectional sync properly
- File watching needs debouncing and proper error handling
- Node identity must be persistent across sessions

### 3. **Protocol Design**
- Need separate protocols for different concerns (metadata vs blob transfer)
- Protocol handlers must properly track connected peers
- Connection state needs to be shared across components

## Better Architecture

### Modular Components

1. **Core Module** (`sync_core/`)
   - `Identity`: Node keypair and ID management
   - `Namespace`: Namespace key and membership
   - `State`: Sync state management

2. **Network Module** (`network/`)
   - `Connection`: Peer connection management
   - `Discovery`: Peer discovery mechanisms
   - `Transport`: Endpoint and protocol routing

3. **Storage Module** (`storage/`)
   - `BlobStore`: Content-addressed file storage
   - `MetadataStore`: CRDT document storage
   - `FileStore`: Local file system interface

4. **Sync Module** (`sync/`)
   - `MetadataSync`: Automerge synchronization
   - `BlobSync`: Blob transfer coordination
   - `SyncCoordinator`: Orchestrates metadata and blob sync

5. **Watcher Module** (`watcher/`)
   - `FileWatcher`: File system monitoring
   - `ChangeQueue`: Debounced change processing

### Design Principles

1. **Single Responsibility**: Each module has one clear purpose
2. **Dependency Injection**: Components receive dependencies rather than creating them
3. **Event-Driven**: Use channels for inter-component communication
4. **Testability**: Each component can be tested in isolation
5. **Clear Interfaces**: Well-defined APIs between modules

### Implementation Strategy

1. **Phase 1: Core Infrastructure**
   - Identity management
   - Basic networking
   - Storage abstractions

2. **Phase 2: Basic Sync**
   - Metadata synchronization
   - Blob transfer
   - File watching

3. **Phase 3: Discovery & Scale**
   - Namespace-based discovery
   - Multiple peer support
   - Conflict resolution

4. **Phase 4: Production Features**
   - Encryption
   - Compression
   - Selective sync

## Testing Strategy

1. **Unit Tests**: Test each module independently
2. **Integration Tests**: Test module interactions
3. **End-to-End Tests**: Full system tests with multiple nodes
4. **Property Tests**: Test sync properties (convergence, consistency)

## Configuration Management

1. **Layered Configuration**
   - Default values in code
   - User config file
   - Environment variables
   - Command-line flags

2. **Versioned Config Format**
   - Support config migration
   - Backward compatibility

3. **Separate Runtime State**
   - Config vs runtime state
   - Persistent vs ephemeral data