use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub content_hash: iroh_blobs::Hash,
    pub size: u64,
    pub modified_ms: u64,
    pub deleted: bool,
    pub device_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub node_id: iroh::NodeId,
    pub last_seen_ms: u64,
}

#[derive(Debug, Clone)]
pub struct SyncState {
    pub sync_root: PathBuf,
    pub device_info: DeviceInfo,
    pub namespace_key: [u8; 32],
    pub connected_peers: Vec<iroh::NodeId>,
}