use anyhow::Result;
use iroh::{
    endpoint::{Connection, RecvStream, SendStream},
};
use iroh_blobs::Hash;
use std::sync::Arc;
use crate::file_store::FileStore;

const BLOB_SYNC_ALPN: &[u8] = b"treesync-blob/1";

#[derive(Debug)]
enum BlobMessage {
    Request { hash: Hash },
    Response { hash: Hash, data: Vec<u8> },
    NotFound { hash: Hash },
    End,
}

impl BlobMessage {
    async fn send(&self, stream: &mut SendStream) -> Result<()> {
        match self {
            BlobMessage::Request { hash } => {
                stream.write_all(&[1u8]).await?;
                stream.write_all(hash.as_bytes()).await?;
            }
            BlobMessage::Response { hash, data } => {
                stream.write_all(&[2u8]).await?;
                stream.write_all(hash.as_bytes()).await?;
                stream.write_all(&(data.len() as u64).to_le_bytes()).await?;
                stream.write_all(data).await?;
            }
            BlobMessage::NotFound { hash } => {
                stream.write_all(&[3u8]).await?;
                stream.write_all(hash.as_bytes()).await?;
            }
            BlobMessage::End => {
                stream.write_all(&[0u8]).await?;
            }
        }
        Ok(())
    }

    async fn receive(stream: &mut RecvStream) -> Result<Self> {
        let mut msg_type = [0u8; 1];
        stream.read_exact(&mut msg_type).await?;

        match msg_type[0] {
            0 => Ok(BlobMessage::End),
            1 => {
                let mut hash_bytes = [0u8; 32];
                stream.read_exact(&mut hash_bytes).await?;
                Ok(BlobMessage::Request {
                    hash: Hash::from_bytes(hash_bytes),
                })
            }
            2 => {
                let mut hash_bytes = [0u8; 32];
                stream.read_exact(&mut hash_bytes).await?;

                let mut len_bytes = [0u8; 8];
                stream.read_exact(&mut len_bytes).await?;
                let len = u64::from_le_bytes(len_bytes) as usize;

                let mut data = vec![0u8; len];
                stream.read_exact(&mut data).await?;

                Ok(BlobMessage::Response {
                    hash: Hash::from_bytes(hash_bytes),
                    data,
                })
            }
            3 => {
                let mut hash_bytes = [0u8; 32];
                stream.read_exact(&mut hash_bytes).await?;
                Ok(BlobMessage::NotFound {
                    hash: Hash::from_bytes(hash_bytes),
                })
            }
            _ => anyhow::bail!("Unknown message type: {}", msg_type[0]),
        }
    }
}

pub async fn sync_blobs_client(
    conn: &Connection,
    file_store: Arc<FileStore>,
    missing_hashes: Vec<Hash>,
) -> Result<()> {
    let (mut send, mut recv) = conn.open_bi().await?;

    for hash in missing_hashes {
        BlobMessage::Request { hash }.send(&mut send).await?;

        match BlobMessage::receive(&mut recv).await? {
            BlobMessage::Response { hash: recv_hash, data } => {
                if recv_hash == hash {
                    file_store.store_blob(&hash, &data).await?;
                    tracing::info!("Received blob: {}", hash);
                }
            }
            BlobMessage::NotFound { .. } => {
                tracing::warn!("Blob not found on peer: {}", hash);
            }
            _ => {}
        }
    }

    BlobMessage::End.send(&mut send).await?;
    Ok(())
}

pub async fn sync_blobs_server(
    conn: Connection,
    file_store: Arc<FileStore>,
) -> Result<()> {
    let (mut send, mut recv) = conn.accept_bi().await?;

    loop {
        match BlobMessage::receive(&mut recv).await? {
            BlobMessage::Request { hash } => {
                if file_store.has_blob(&hash).await? {
                    let data = file_store.get_blob_content(&hash).await?;
                    BlobMessage::Response { hash, data }.send(&mut send).await?;
                } else {
                    BlobMessage::NotFound { hash }.send(&mut send).await?;
                }
            }
            BlobMessage::End => break,
            _ => {}
        }
    }

    Ok(())
}