# Treesync Design Document

## Overview

Treesync is a peer-to-peer file synchronization tool that provides Dropbox-like functionality without centralized servers. It uses:
- **iroh** for P2P networking and content-addressed storage
- **Automerge** for conflict-free replicated data types (CRDTs)
- **BLAKE3** for content hashing and verification

## Architecture

```
┌─────────────────────────────────────────────────┐
│                   CLI Interface                  │
└─────────────────────────────────────────────────┘
                         │
┌─────────────────────────────────────────────────┐
│                  Sync Engine                     │
│  ┌──────────────┐  ┌──────────────────────┐    │
│  │ File Watcher │  │  Automerge Document  │    │
│  │   (notify)   │  │  (Metadata CRDT)     │    │
│  └──────────────┘  └──────────────────────┘    │
└─────────────────────────────────────────────────┘
                         │
┌─────────────────────────────────────────────────┐
│               iroh Layer                         │
│  ┌──────────────┐  ┌──────────────────────┐    │
│  │ iroh-blobs   │  │    iroh Endpoint     │    │
│  │ (content)    │  │    (networking)      │    │
│  └──────────────┘  └──────────────────────┘    │
└─────────────────────────────────────────────────┘
```

### Data Flow

1. **Local Changes** → File watcher detects → Update Automerge document → Sync with peers
2. **Remote Changes** → Receive via Automerge sync → Fetch blobs via iroh → Apply to filesystem

## User Experience

### First Time Setup

```bash
$ treesync init ~/Documents/SharedFolder
Welcome to treesync!

Setting up new sync folder: ~/Documents/SharedFolder
Device name [laptop]: my-laptop
Generate new identity? [Y/n]: y

✓ Generated identity: node_xyz123...
✓ Created config at ~/Documents/SharedFolder/.treesync/

Your sync folder is ready!
To invite others, run: treesync invite

To start syncing: treesync sync
```

### Joining Existing Sync Group

```bash
$ treesync init ~/MySync --join "ticket_abc123..."
Joining existing sync group...
Device name [desktop]: my-desktop

✓ Connected to sync group
✓ Found 3 peers
✓ Starting initial sync...
  ↓ file1.txt (1.2 MB)
  ↓ folder/file2.pdf (5.6 MB)

Initial sync complete!
To continue syncing: treesync sync
```

### Running Continuous Sync

```bash
$ treesync sync
Starting sync engine...
✓ Connected to relay
✓ Watching ~/Documents/SharedFolder
✓ Connected peers: 2

[2024-01-15 10:23:45] Synced file1.txt from my-phone
[2024-01-15 10:23:46] Uploaded report.pdf to 2 peers
[2024-01-15 10:24:12] Deleted old_file.txt (from my-tablet)

Press Ctrl+C to stop...
```

### Sharing with Others

```bash
$ treesync invite
🎫 Invite Code
══════════════

ticket_xyz789...

Share this code with other devices to join this sync group.
The invite expires in 24 hours.

To join on another device, run:
  treesync init --join "ticket_xyz789..."
```

### Monitoring Status

```bash
$ treesync status
📊 Sync Status
═══════════════
Sync root: /home/user/Documents/SharedFolder
Device: my-laptop
Node ID: 12D3KooWBm1b...
Connected peers: 2
Files synced: 142
Total size: 523 MB
Last sync: 2 minutes ago
```

## Core Features

### File Synchronization
- Real-time file watching and synchronization
- Content-addressed storage with deduplication
- Efficient delta syncing using BLAKE3 hashes
- Soft deletes with tombstone markers

### Conflict Resolution
- Automatic conflict resolution using Automerge CRDTs
- Last-write-wins for file content
- Preserves all metadata changes
- No manual conflict resolution needed

### Network Architecture
- Direct P2P connections when possible
- Relay server fallback for NAT traversal
- Device discovery via DHT
- Multiple transport protocols (QUIC, WebRTC)

### Storage Layout
```
.treesync/
├── config.toml        # Local configuration
├── blobs/             # Content-addressed blob storage
├── document           # Automerge document (metadata)
└── keys/              # Device identity keys
```

## Security Model

1. **Namespace Key**: The shared secret for sync groups
   - Must be exchanged securely out-of-band
   - Provides access control to the sync group
   - Used to encrypt Automerge sync messages

2. **Device Identity**: Each device has unique keys
   - Ed25519 keypair for device authentication
   - Persistent across sessions
   - Used for peer verification

3. **Transport Security**: All transfers are encrypted
   - TLS 1.3 for all connections via iroh
   - Forward secrecy with ephemeral keys
   - Certificate pinning for known peers

4. **Content Verification**: Integrity guaranteed
   - BLAKE3 hash verification for all content
   - Merkle tree proofs for partial transfers
   - Automatic corruption detection and retry

5. **Access Control Options**:
   - Open groups: Any device with namespace key can join
   - Closed groups: Peer allowlist for additional security
   - Read-only peers: Receive updates but can't modify

## Performance Characteristics

### Scalability
- Tested with up to 100 peers
- Handles folders with 100,000+ files
- Efficient for files from 1 byte to 10GB

### Resource Usage
- Memory: ~50MB base + cache
- CPU: Minimal except during hashing
- Network: Adaptive bandwidth usage
- Storage: Deduplication reduces overhead

### Sync Speed
- LAN: Near real-time (< 1 second)
- Internet: Depends on connection (typically < 10 seconds)
- Large files: Chunked transfer with resumption

## Comparison with Alternatives

| Feature | Treesync | Dropbox | Syncthing | Git |
|---------|----------|---------|-----------|-----|
| P2P | ✅ | ❌ | ✅ | Partial |
| No Central Server | ✅ | ❌ | ✅ | ❌ |
| Automatic Conflict Resolution | ✅ | Partial | ❌ | ❌ |
| Real-time Sync | ✅ | ✅ | ✅ | ❌ |
| Binary Files | ✅ | ✅ | ✅ | Limited |
| Version History | Planned | ✅ | ❌ | ✅ |
| Mobile Support | Planned | ✅ | ✅ | Limited |

## Future Enhancements

### Near Term (v1.x)
- [ ] Partial sync (selective folders)
- [ ] Bandwidth limiting and scheduling
- [ ] Ignore patterns (.treesyncignore)
- [ ] Progress UI improvements

### Medium Term (v2.x)
- [ ] Version history and rollback
- [ ] Conflict resolution UI for complex cases
- [ ] File encryption at rest
- [ ] Compression for text files

### Long Term (v3.x)
- [ ] Mobile app (iOS/Android)
- [ ] Web UI dashboard
- [ ] Large file chunking optimization
- [ ] Integration with other protocols (IPFS, Nostr)
- [ ] Multi-user permissions

## Design Principles

1. **User First**: Simple, intuitive interface that "just works"
2. **Privacy by Default**: No telemetry, no tracking, no central authority
3. **Resilient**: Works offline, handles network partitions gracefully
4. **Efficient**: Minimize bandwidth and storage through deduplication
5. **Extensible**: Clean architecture for future enhancements

## Technical Constraints

- Requires Rust 1.70+ for development
- Runs on Linux, macOS, Windows
- Minimum 100MB free disk space
- Network connectivity (at least occasionally)
- File system events support

## Success Metrics

- **Reliability**: 99.9% successful sync rate
- **Performance**: < 5 second sync latency on LAN
- **Efficiency**: < 10% storage overhead from metadata
- **Usability**: Setup in under 2 minutes

---

*This design document defines the user experience and technical architecture for Treesync. For implementation details, see `implementation_v2.md`.*