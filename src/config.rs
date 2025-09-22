use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub sync_root: PathBuf,
    pub device_name: String,
    pub namespace_key: String,
    pub relay_url: Option<String>,
    pub ignore_patterns: Vec<String>,
    pub initial_peers: Vec<String>,  // List of peer_id@addr for initial connections
}

impl Config {
    pub fn new(sync_root: PathBuf, device_name: String) -> Self {
        let namespace_key = blake3::hash(b"default-namespace").to_hex().to_string();

        Self {
            sync_root,
            device_name,
            namespace_key,
            relay_url: None,
            ignore_patterns: vec![
                ".treesync/".to_string(),
                "*.tmp".to_string(),
                ".DS_Store".to_string(),
                "Thumbs.db".to_string(),
            ],
            initial_peers: Vec::new(),
        }
    }

    pub fn config_dir(sync_root: &Path) -> PathBuf {
        sync_root.join(".treesync")
    }

    pub fn config_file(sync_root: &Path) -> PathBuf {
        Self::config_dir(sync_root).join("config.toml")
    }

    pub async fn load(sync_root: &Path) -> Result<Self> {
        let config_file = Self::config_file(sync_root);
        let contents = fs::read_to_string(&config_file)
            .await
            .context("Failed to read config file")?;
        toml::from_str(&contents).context("Failed to parse config file")
    }

    pub async fn save(&self, sync_root: &Path) -> Result<()> {
        let config_dir = Self::config_dir(sync_root);
        fs::create_dir_all(&config_dir)
            .await
            .context("Failed to create config directory")?;

        let config_file = Self::config_file(sync_root);
        let contents = toml::to_string_pretty(self)
            .context("Failed to serialize config")?;

        fs::write(&config_file, contents)
            .await
            .context("Failed to write config file")?;

        Ok(())
    }

    pub fn namespace_key_bytes(&self) -> Result<[u8; 32]> {
        let bytes = hex::decode(&self.namespace_key)
            .context("Invalid namespace key")?;

        if bytes.len() != 32 {
            anyhow::bail!("Namespace key must be 32 bytes");
        }

        let mut key = [0u8; 32];
        key.copy_from_slice(&bytes);
        Ok(key)
    }
}