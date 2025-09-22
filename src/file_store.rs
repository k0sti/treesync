use anyhow::{Context, Result};
use iroh_blobs::Hash;
use std::path::{Path, PathBuf};
use tokio::fs;

#[derive(Clone, Debug)]
pub struct FileStore {
    sync_root: PathBuf,
    blob_dir: PathBuf,
}

impl FileStore {
    pub async fn new(sync_root: PathBuf) -> Result<Self> {
        let blob_dir = sync_root.join(".treesync").join("blobs");
        fs::create_dir_all(&blob_dir).await?;

        Ok(Self { sync_root, blob_dir })
    }

    pub async fn import_file(&self, path: &Path) -> Result<Hash> {
        let content = fs::read(path)
            .await
            .context("Failed to read file")?;

        let hash = blake3::hash(&content);
        let hash_bytes = hash.as_bytes();
        let iroh_hash = Hash::from_bytes(*hash_bytes);

        let blob_path = self.blob_dir.join(hex::encode(hash_bytes));
        fs::write(&blob_path, content)
            .await
            .context("Failed to write blob")?;

        Ok(iroh_hash)
    }

    pub async fn export_file(&self, hash: Hash, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .await
                .context("Failed to create parent directory")?;
        }

        let hash_bytes = hash.as_bytes();
        let blob_path = self.blob_dir.join(hex::encode(hash_bytes));

        let content = fs::read(&blob_path)
            .await
            .context("Failed to read blob")?;

        fs::write(path, content)
            .await
            .context("Failed to write file")?;

        Ok(())
    }

    pub async fn has_blob(&self, hash: &Hash) -> Result<bool> {
        let hash_bytes = hash.as_bytes();
        let blob_path = self.blob_dir.join(hex::encode(hash_bytes));
        Ok(blob_path.exists())
    }

    pub async fn get_blob_content(&self, hash: &Hash) -> Result<Vec<u8>> {
        let hash_bytes = hash.as_bytes();
        let blob_path = self.blob_dir.join(hex::encode(hash_bytes));

        fs::read(&blob_path)
            .await
            .context("Failed to read blob")
    }

    pub async fn store_blob(&self, hash: &Hash, content: &[u8]) -> Result<()> {
        let hash_bytes = hash.as_bytes();
        let blob_path = self.blob_dir.join(hex::encode(hash_bytes));

        fs::write(&blob_path, content)
            .await
            .context("Failed to store blob")?;

        Ok(())
    }
}