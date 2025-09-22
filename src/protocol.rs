use std::sync::Arc;
use std::collections::HashMap;

use anyhow::Result;
use automerge::{
    Automerge,
    sync::{self, SyncDoc},
    transaction::Transactable,
};
use iroh::{
    endpoint::{Connection, RecvStream, SendStream},
    protocol::{AcceptError, ProtocolHandler},
};
use tokio::sync::{Mutex, mpsc};

use crate::types::FileEntry;

#[derive(Debug, Clone)]
pub struct TreesyncProtocol {
    inner: Arc<Mutex<Automerge>>,
    sync_finished: mpsc::Sender<Automerge>,
    files: Arc<Mutex<HashMap<String, FileEntry>>>,
    pub connected_peers: Arc<Mutex<Vec<iroh::NodeId>>>,
}

impl TreesyncProtocol {
    pub const ALPN: &'static [u8] = b"treesync/1";

    pub fn new(doc: Automerge, sync_finished: mpsc::Sender<Automerge>) -> Arc<Self> {
        Arc::new(Self {
            inner: Arc::new(Mutex::new(doc)),
            sync_finished,
            files: Arc::new(Mutex::new(HashMap::new())),
            connected_peers: Arc::new(Mutex::new(Vec::new())),
        })
    }

    pub async fn fork_doc(&self) -> Automerge {
        let automerge = self.inner.lock().await;
        automerge.fork()
    }

    pub async fn merge_doc(&self, doc: &mut Automerge) -> Result<()> {
        let mut automerge = self.inner.lock().await;
        automerge.merge(doc)?;
        Ok(())
    }

    pub async fn update_file(&self, entry: FileEntry) -> Result<()> {
        let mut doc = self.fork_doc().await;
        let mut t = doc.transaction();

        let file_key = format!("files.{}", entry.path);
        let json_str = serde_json::to_string(&entry)?;
        t.put(automerge::ROOT, file_key.clone(), json_str)?;
        t.commit();

        self.merge_doc(&mut doc).await?;

        let mut files = self.files.lock().await;
        files.insert(entry.path.clone(), entry);

        Ok(())
    }

    pub async fn get_files(&self) -> HashMap<String, FileEntry> {
        let files = self.files.lock().await;
        files.clone()
    }

    async fn send_msg(msg: Option<automerge::sync::Message>, send: &mut SendStream) -> Result<()> {
        if let Some(msg) = msg {
            let encoded = msg.encode();
            send.write_all(&(encoded.len() as u64).to_le_bytes()).await?;
            send.write_all(&encoded).await?;
        } else {
            send.write_all(&0u64.to_le_bytes()).await?;
        }
        Ok(())
    }

    async fn recv_msg(recv: &mut RecvStream) -> Result<Option<automerge::sync::Message>> {
        let mut incoming_len = [0u8; 8];
        recv.read_exact(&mut incoming_len).await?;
        let len = u64::from_le_bytes(incoming_len);

        if len == 0 {
            return Ok(None);
        }

        let mut buffer = vec![0u8; len as usize];
        recv.read_exact(&mut buffer).await?;
        let msg = automerge::sync::Message::decode(&buffer)?;

        Ok(Some(msg))
    }

    pub async fn initiate_sync(self: Arc<Self>, conn: Connection) -> Result<()> {
        let (mut send, mut recv) = conn.open_bi().await?;

        let mut doc = self.fork_doc().await;
        let mut sync_state = sync::State::new();

        loop {
            let our_msg = doc.generate_sync_message(&mut sync_state);
            let is_local_done = our_msg.is_none();
            Self::send_msg(our_msg, &mut send).await?;

            let their_msg = Self::recv_msg(&mut recv).await?;
            let is_remote_done = their_msg.is_none();

            if let Some(sync_msg) = their_msg {
                doc.receive_sync_message(&mut sync_state, sync_msg)?;
                self.merge_doc(&mut doc).await?;
                self.update_files_from_doc(&doc).await?;
            }

            if is_remote_done && is_local_done {
                break;
            }
        }

        conn.close(0u32.into(), b"sync complete");

        Ok(())
    }

    pub async fn respond_sync(&self, conn: Connection) -> Result<iroh::NodeId> {
        let remote_id = conn.remote_node_id()?;

        let (mut send, mut recv) = conn.accept_bi().await?;

        let mut doc = self.fork_doc().await;
        let mut sync_state = sync::State::new();

        loop {
            let their_msg = Self::recv_msg(&mut recv).await?;
            let is_remote_done = their_msg.is_none();

            if let Some(sync_msg) = their_msg {
                doc.receive_sync_message(&mut sync_state, sync_msg)?;
                self.merge_doc(&mut doc).await?;
                self.update_files_from_doc(&doc).await?;
            }

            let our_msg = doc.generate_sync_message(&mut sync_state);
            let is_local_done = our_msg.is_none();
            Self::send_msg(our_msg, &mut send).await?;

            if is_remote_done && is_local_done {
                break;
            }
        }

        conn.closed().await;

        Ok(remote_id)
    }

    async fn update_files_from_doc(&self, doc: &Automerge) -> Result<()> {
        use automerge::ReadDoc;

        let mut files = self.files.lock().await;
        files.clear();

        let keys: Vec<_> = doc.keys(automerge::ROOT).collect();
        for key in keys {
            if key.starts_with("files.") {
                if let Some((value, _)) = doc.get(automerge::ROOT, &key)? {
                    match value {
                        automerge::Value::Scalar(s) => {
                            if let automerge::ScalarValue::Str(json_str) = s.as_ref() {
                                if let Ok(entry) = serde_json::from_str::<FileEntry>(json_str.as_str()) {
                                    files.insert(entry.path.clone(), entry);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        Ok(())
    }
}

impl ProtocolHandler for TreesyncProtocol {
    async fn accept(&self, conn: Connection) -> Result<(), iroh::protocol::AcceptError> {
        let remote_id = self.respond_sync(conn)
            .await
            .map_err(anyhow::Error::into_boxed_dyn_error)?;

        let mut peers = self.connected_peers.lock().await;
        if !peers.contains(&remote_id) {
            peers.push(remote_id);
            println!("✓ Peer connected: {}", remote_id);
        }

        self.sync_finished
            .send(self.fork_doc().await)
            .await
            .map_err(AcceptError::from_err)?;

        Ok(())
    }
}