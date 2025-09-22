use anyhow::Result;
use notify::{Event, EventKind, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

pub struct FileWatcher {
    sync_root: PathBuf,
    tx: mpsc::UnboundedSender<FileChange>,
}

#[derive(Debug, Clone)]
pub enum FileChange {
    Created(PathBuf),
    Modified(PathBuf),
    Deleted(PathBuf),
}

impl FileWatcher {
    pub fn new(sync_root: PathBuf) -> (Self, mpsc::UnboundedReceiver<FileChange>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (Self { sync_root, tx }, rx)
    }

    pub fn start(self) -> Result<()> {
        let sync_root = self.sync_root.clone();
        let tx = self.tx.clone();

        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                if let Err(e) = watch_directory(&sync_root, tx).await {
                    tracing::error!("File watcher error: {}", e);
                }
            });
        });

        Ok(())
    }
}

async fn watch_directory(
    path: &Path,
    tx: mpsc::UnboundedSender<FileChange>,
) -> Result<()> {
    let (notify_tx, mut notify_rx) = mpsc::unbounded_channel();

    let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
        if let Ok(event) = res {
            let _ = notify_tx.send(event);
        }
    })?;

    watcher.watch(path, RecursiveMode::Recursive)?;

    while let Some(event) = notify_rx.recv().await {
        if should_ignore_path(&event.paths) {
            continue;
        }

        match event.kind {
            EventKind::Create(_) => {
                for path in event.paths {
                    tx.send(FileChange::Created(path))?;
                }
            }
            EventKind::Modify(_) => {
                for path in event.paths {
                    tx.send(FileChange::Modified(path))?;
                }
            }
            EventKind::Remove(_) => {
                for path in event.paths {
                    tx.send(FileChange::Deleted(path))?;
                }
            }
            _ => {}
        }
    }

    Ok(())
}

fn should_ignore_path(paths: &[PathBuf]) -> bool {
    for path in paths {
        if let Some(path_str) = path.to_str() {
            if path_str.contains(".treesync") ||
               path_str.ends_with(".tmp") ||
               path_str.ends_with(".DS_Store") ||
               path_str.ends_with("Thumbs.db") {
                return true;
            }
        }
    }
    false
}