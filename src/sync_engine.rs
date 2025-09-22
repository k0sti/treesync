use anyhow::{Context, Result};
use automerge::Automerge;
use iroh::{Endpoint, protocol::Router, NodeAddr};
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use walkdir::WalkDir;

use crate::{
    blob_protocol::BlobProtocol,
    blob_sync,
    config::Config,
    file_store::FileStore,
    protocol::TreesyncProtocol,
    types::{DeviceInfo, FileEntry, SyncState},
    watcher::{FileChange, FileWatcher},
};

pub struct SyncEngine {
    config: Config,
    protocol: Arc<TreesyncProtocol>,
    file_store: FileStore,
    sync_state: SyncState,
    pub endpoint: Endpoint,
}

impl SyncEngine {
    pub async fn new(config: Config) -> Result<Self> {
        let sync_root = config.sync_root.clone();
        let file_store = FileStore::new(sync_root.clone()).await?;

        let (sync_tx, _sync_rx) = mpsc::channel(10);
        let protocol = TreesyncProtocol::new(Automerge::new(), sync_tx);

        // Load or generate node keypair for consistent identity
        let secret_key = Self::load_or_create_secret_key(&sync_root).await?;

        let endpoint = Endpoint::builder()
            .secret_key(secret_key)
            .discovery_n0()           // DNS discovery via n0 servers
            .discovery_local_network() // mDNS for LAN discovery
            .discovery_dht()          // BitTorrent mainline DHT (Pkarr)
            .bind()
            .await?;

        let node_id = endpoint.node_id();

        let device_info = DeviceInfo {
            id: config.device_name.clone(),
            name: config.device_name.clone(),
            node_id,
            last_seen_ms: current_time_ms(),
        };

        let sync_state = SyncState {
            sync_root: sync_root.clone(),
            device_info,
            namespace_key: config.namespace_key_bytes()?,
            connected_peers: Vec::new(),
        };

        Ok(Self {
            config,
            protocol,
            file_store,
            sync_state,
            endpoint,
        })
    }

    pub async fn init_folder(&mut self) -> Result<()> {
        let sync_root = self.sync_state.sync_root.clone();
        self.config.save(&sync_root).await?;

        self.scan_directory(&sync_root).await?;

        println!("✓ Initialized sync folder: {:?}", self.sync_state.sync_root);
        println!("✓ Device: {}", self.sync_state.device_info.name);
        println!("✓ Node ID: {}", self.sync_state.device_info.node_id);

        Ok(())
    }

    pub async fn start_sync(&mut self) -> Result<()> {
        let blob_protocol = BlobProtocol::new(Arc::new(self.file_store.clone()));
        let _router = Router::builder(self.endpoint.clone())
            .accept(TreesyncProtocol::ALPN, self.protocol.clone())
            .accept(BlobProtocol::ALPN, blob_protocol)
            .spawn();

        println!("Starting sync engine...");
        println!("✓ Node ID: {}", self.sync_state.device_info.node_id);
        println!("✓ Discovery enabled: mDNS, DHT, DNS");

        let local_addrs = self.endpoint.bound_sockets();
        if let Some(addr) = local_addrs.iter().next() {
            println!("✓ Listening on: {}", addr);
            println!();
            println!("To connect from another node, run:");
            println!("  treesync sync <path> --connect {}@{}",
                self.sync_state.device_info.node_id, addr);
            println!();
        }

        self.scan_and_share_files().await?;

        // Start discovery task for namespace-based peer finding
        self.start_discovery_task();

        let (watcher, mut file_changes) = FileWatcher::new(self.sync_state.sync_root.clone());
        watcher.start()?;

        println!("✓ Watching {:?}", self.sync_state.sync_root);

        loop {
            tokio::select! {
                Some(change) = file_changes.recv() => {
                    if let Err(e) = self.handle_file_change(change).await {
                        tracing::error!("Error handling file change: {}", e);
                    }

                    let protocol_peers = self.protocol.connected_peers.lock().await.clone();
                    let all_peers: Vec<_> = self.sync_state.connected_peers.iter().copied()
                        .chain(protocol_peers.iter().copied())
                        .collect();

                    for peer_id in all_peers {
                        if let Err(e) = self.trigger_sync_with_peer(peer_id).await {
                            tracing::error!("Error syncing with peer {}: {}", peer_id, e);
                        }
                    }
                }
                _ = tokio::time::sleep(tokio::time::Duration::from_secs(10)) => {
                    if let Err(e) = self.sync_with_peers().await {
                        tracing::error!("Error in periodic sync: {}", e);
                    }

                    let protocol_peers = self.protocol.connected_peers.lock().await.clone();
                    let all_peers: Vec<_> = self.sync_state.connected_peers.iter().copied()
                        .chain(protocol_peers.iter().copied())
                        .collect();

                    for peer_id in all_peers {
                        if let Err(e) = self.trigger_sync_with_peer(peer_id).await {
                            tracing::error!("Error syncing with peer {}: {}", peer_id, e);
                        }
                    }
                }
            }
        }
    }

    pub async fn connect_to_peer(&mut self, peer_id: iroh::NodeId) -> Result<()> {
        // Skip if already connected
        if self.sync_state.connected_peers.contains(&peer_id) {
            return Ok(());
        }

        let node_addr = NodeAddr::new(peer_id);
        let conn = self.endpoint
            .connect(node_addr, TreesyncProtocol::ALPN)
            .await?;

        self.protocol.clone().initiate_sync(conn).await?;

        self.sync_state.connected_peers.push(peer_id);
        println!("✓ Connected to peer: {} (via discovery)", peer_id);

        // Scan and sync files after connection
        self.scan_and_share_files().await?;
        self.sync_with_peers().await?;

        Ok(())
    }

    pub async fn connect_to_peer_direct(&mut self, peer_id: iroh::NodeId, addr: std::net::SocketAddr) -> Result<()> {
        // Skip if already connected
        if self.sync_state.connected_peers.contains(&peer_id) {
            return Ok(());
        }

        let mut node_addr = NodeAddr::new(peer_id);
        node_addr = node_addr.with_direct_addresses(vec![addr]);

        let conn = self.endpoint
            .connect(node_addr, TreesyncProtocol::ALPN)
            .await?;

        self.protocol.clone().initiate_sync(conn).await?;

        self.sync_state.connected_peers.push(peer_id);
        println!("✓ Connected to peer: {} at {}", peer_id, addr);

        // Scan and sync files after connection
        self.scan_and_share_files().await?;
        self.sync_with_peers().await?;

        Ok(())
    }

    async fn trigger_sync_with_peer(&self, peer_id: iroh::NodeId) -> Result<()> {
        let node_addr = NodeAddr::new(peer_id);

        match self.endpoint.connect(node_addr, TreesyncProtocol::ALPN).await {
            Ok(conn) => {
                self.protocol.clone().initiate_sync(conn).await?;
            }
            Err(e) => {
                tracing::debug!("Could not sync with peer {}: {}", peer_id, e);
            }
        }

        Ok(())
    }

    pub fn get_invite_code(&self) -> String {
        let addrs = self.endpoint.bound_sockets();
        let addr = addrs.iter()
            .find(|a| !a.ip().is_loopback() && !a.ip().is_unspecified())
            .or_else(|| addrs.iter().find(|a| !a.ip().is_unspecified()))
            .map(|a| a.to_string())
            .unwrap_or_else(|| "no-addr".to_string());

        format!("ticket_{}_{}_{}",
            hex::encode(&self.sync_state.namespace_key),
            self.sync_state.device_info.node_id,
            addr
        )
    }

    pub fn parse_invite_code(code: &str) -> Result<(Vec<u8>, iroh::NodeId, Option<std::net::SocketAddr>)> {
        let parts: Vec<&str> = code.strip_prefix("ticket_")
            .context("Invalid invite code format")?
            .split('_')
            .collect();

        if parts.len() < 2 || parts.len() > 3 {
            anyhow::bail!("Invalid invite code format");
        }

        let namespace = hex::decode(parts[0])?;
        let node_id = parts[1].parse()?;

        let addr = if parts.len() == 3 && parts[2] != "no-addr" {
            parts[2].parse::<std::net::SocketAddr>().ok()
        } else {
            None
        };

        Ok((namespace, node_id, addr))
    }

    pub async fn scan_and_share_files(&mut self) -> Result<()> {
        self.scan_directory(&self.sync_state.sync_root.clone()).await?;
        Ok(())
    }

    async fn scan_directory(&mut self, path: &Path) -> Result<()> {
        for entry in WalkDir::new(path)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let file_path = entry.path();

            if should_ignore(file_path) {
                continue;
            }

            let relative_path = file_path
                .strip_prefix(&self.sync_state.sync_root)?
                .to_string_lossy()
                .to_string();

            let metadata = tokio::fs::metadata(file_path).await?;
            let hash = self.file_store.import_file(file_path).await?;

            let file_entry = FileEntry {
                path: relative_path,
                content_hash: hash,
                size: metadata.len(),
                modified_ms: metadata.modified()?
                    .duration_since(UNIX_EPOCH)?
                    .as_millis() as u64,
                deleted: false,
                device_id: self.sync_state.device_info.id.clone(),
            };

            self.protocol.update_file(file_entry).await?;
        }

        Ok(())
    }

    async fn handle_file_change(&mut self, change: FileChange) -> Result<()> {
        match change {
            FileChange::Created(path) | FileChange::Modified(path) => {
                if should_ignore(&path) {
                    return Ok(());
                }

                let metadata = tokio::fs::metadata(&path).await?;
                if metadata.is_dir() {
                    return Ok(());
                }

                let relative_path = path
                    .strip_prefix(&self.sync_state.sync_root)?
                    .to_string_lossy()
                    .to_string();

                let hash = self.file_store.import_file(&path).await?;

                let file_entry = FileEntry {
                    path: relative_path.clone(),
                    content_hash: hash,
                    size: metadata.len(),
                    modified_ms: current_time_ms(),
                    deleted: false,
                    device_id: self.sync_state.device_info.id.clone(),
                };

                self.protocol.update_file(file_entry).await?;
                println!("[{}] Modified: {}", current_time_str(), relative_path);
            }
            FileChange::Deleted(path) => {
                let relative_path = path
                    .strip_prefix(&self.sync_state.sync_root)?
                    .to_string_lossy()
                    .to_string();

                let file_entry = FileEntry {
                    path: relative_path.clone(),
                    content_hash: iroh_blobs::Hash::from_bytes([0; 32]),
                    size: 0,
                    modified_ms: current_time_ms(),
                    deleted: true,
                    device_id: self.sync_state.device_info.id.clone(),
                };

                self.protocol.update_file(file_entry).await?;
                println!("[{}] Deleted: {}", current_time_str(), relative_path);
            }
        }

        Ok(())
    }

    async fn sync_with_peers(&mut self) -> Result<()> {
        let files = self.protocol.get_files().await;
        let mut missing_blobs = Vec::new();

        for (_path, entry) in &files {
            if entry.device_id == self.sync_state.device_info.id {
                continue;
            }

            let full_path = self.sync_state.sync_root.join(&entry.path);

            if entry.deleted {
                if full_path.exists() {
                    tokio::fs::remove_file(&full_path).await?;
                    println!("[{}] Deleted: {} (from {})",
                        current_time_str(), entry.path, entry.device_id);
                }
            } else {
                if !self.file_store.has_blob(&entry.content_hash).await? {
                    println!("[{}] Missing blob for: {} (hash: {})",
                        current_time_str(), entry.path, entry.content_hash);
                    missing_blobs.push(entry.content_hash);
                }
            }
        }

        let protocol_peers = self.protocol.connected_peers.lock().await.clone();
        let all_peers: Vec<_> = self.sync_state.connected_peers.iter().copied()
            .chain(protocol_peers.iter().copied())
            .collect();

        if !missing_blobs.is_empty() && !all_peers.is_empty() {
            for peer_id in &all_peers {
                let node_addr = NodeAddr::new(*peer_id);
                match self.endpoint.connect(node_addr, b"treesync-blob/1").await {
                    Ok(conn) => {
                        if let Err(e) = blob_sync::sync_blobs_client(
                            &conn,
                            Arc::new(self.file_store.clone()),
                            missing_blobs.clone()
                        ).await {
                            tracing::error!("Failed to sync blobs with {}: {}", peer_id, e);
                        }
                    }
                    Err(e) => {
                        tracing::debug!("Could not connect for blob sync with {}: {}", peer_id, e);
                    }
                }
            }
        }

        for (_path, entry) in files {
            if entry.device_id == self.sync_state.device_info.id || entry.deleted {
                continue;
            }

            let full_path = self.sync_state.sync_root.join(&entry.path);

            if !full_path.exists() && self.file_store.has_blob(&entry.content_hash).await? {
                if let Some(parent) = full_path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }

                self.file_store.export_file(entry.content_hash, &full_path).await?;
                println!("[{}] Synced: {} from {}",
                    current_time_str(), entry.path, entry.device_id);
            }
        }

        Ok(())
    }

    pub async fn show_status(&self) -> Result<()> {
        let files = self.protocol.get_files().await;
        let total_size: u64 = files.values().map(|f| f.size).sum();

        println!("📊 Sync Status");
        println!("═══════════════");
        println!("Sync root: {:?}", self.sync_state.sync_root);
        println!("Device: {}", self.sync_state.device_info.name);
        println!("Node ID: {}", self.sync_state.device_info.node_id);
        println!("Connected peers: {}", self.sync_state.connected_peers.len());
        println!("Files synced: {}", files.len());
        println!("Total size: {} MB", total_size / (1024 * 1024));

        Ok(())
    }
}

fn should_ignore(path: &Path) -> bool {
    if let Some(path_str) = path.to_str() {
        path_str.contains(".treesync") ||
        path_str.ends_with(".tmp") ||
        path_str.ends_with(".DS_Store") ||
        path_str.ends_with("Thumbs.db")
    } else {
        false
    }
}

fn current_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn current_time_str() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

impl SyncEngine {
    async fn load_or_create_secret_key(sync_root: &Path) -> Result<iroh::SecretKey> {
        let key_path = sync_root.join(".treesync").join("node.key");

        if key_path.exists() {
            // Load existing key
            let key_bytes = tokio::fs::read(&key_path).await?;
            if key_bytes.len() == 32 {
                let mut bytes = [0u8; 32];
                bytes.copy_from_slice(&key_bytes);
                Ok(iroh::SecretKey::from(bytes))
            } else {
                // Invalid key file, generate new one
                let key = iroh::SecretKey::generate(rand::thread_rng());
                tokio::fs::write(&key_path, key.to_bytes()).await?;
                Ok(key)
            }
        } else {
            // Generate and save new key
            let key = iroh::SecretKey::generate(rand::thread_rng());
            if let Some(parent) = key_path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::write(&key_path, key.to_bytes()).await?;
            Ok(key)
        }
    }

    fn start_discovery_task(&self) {
        let endpoint = self.endpoint.clone();
        let namespace_key = self.sync_state.namespace_key.clone();
        let our_node_id = self.sync_state.device_info.node_id;
        let connected_peers = Arc::new(tokio::sync::RwLock::new(self.sync_state.connected_peers.clone()));
        let protocol = self.protocol.clone();

        // Create a discovery item for this namespace to help other nodes find us
        let namespace_hash = iroh_blobs::Hash::from_bytes(
            *blake3::hash(&namespace_key).as_bytes()
        );

        // Spawn a task to periodically discover and connect to namespace peers
        tokio::spawn(async move {
            let mut discovery_interval = tokio::time::interval(tokio::time::Duration::from_secs(10));

            loop {
                discovery_interval.tick().await;

                // Try to discover peers for this namespace
                // The discovery mechanisms (mDNS, DHT, DNS) will help find peers
                // We use the namespace hash as a rendezvous point

                // Announce our presence for this namespace
                // This helps other peers discover us
                tracing::debug!("Discovery: advertising namespace {}", hex::encode(&namespace_key[0..8]));

                // Check for new peers discovered through the protocol
                let protocol_peers = protocol.connected_peers.lock().await.clone();
                let mut current_peers = connected_peers.write().await;

                for peer_id in protocol_peers {
                    if peer_id != our_node_id && !current_peers.contains(&peer_id) {
                        // Try to connect to newly discovered peer
                        let node_addr = NodeAddr::new(peer_id);
                        match endpoint.connect(node_addr, TreesyncProtocol::ALPN).await {
                            Ok(conn) => {
                                if let Ok(()) = protocol.clone().initiate_sync(conn).await {
                                    current_peers.push(peer_id);
                                    println!("[{}] ✓ Auto-connected to peer: {} (discovery)",
                                        current_time_str(), peer_id);
                                }
                            }
                            Err(e) => {
                                // Discovery might not have full addressing info yet
                                tracing::debug!("Discovery: peer {} found but not yet connectable: {}", peer_id, e);
                            }
                        }
                    }
                }
            }
        });
    }
}