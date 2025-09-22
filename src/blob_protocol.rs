use std::sync::Arc;
use anyhow::Result;
use iroh::{
    endpoint::Connection,
    protocol::{AcceptError, ProtocolHandler},
};
use crate::file_store::FileStore;
use crate::blob_sync;

#[derive(Debug, Clone)]
pub struct BlobProtocol {
    file_store: Arc<FileStore>,
}

impl BlobProtocol {
    pub const ALPN: &'static [u8] = b"treesync-blob/1";

    pub fn new(file_store: Arc<FileStore>) -> Arc<Self> {
        Arc::new(Self { file_store })
    }
}

impl ProtocolHandler for BlobProtocol {
    fn accept(&self, conn: Connection) -> impl std::future::Future<Output = Result<(), AcceptError>> + Send {
        let file_store = self.file_store.clone();
        async move {
            if let Err(e) = blob_sync::sync_blobs_server(conn, file_store).await {
                tracing::error!("Blob sync server error: {}", e);
            }
            Ok(())
        }
    }
}