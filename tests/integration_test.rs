use anyhow::Result;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tempfile::TempDir;
use tokio::time::sleep;

struct TestNode {
    _dir: TempDir,
    process: Option<Child>,
    path: PathBuf,
    name: String,
}

impl TestNode {
    fn new(name: &str) -> Result<Self> {
        let dir = TempDir::new()?;
        let path = dir.path().to_path_buf();
        Ok(Self {
            _dir: dir,
            process: None,
            path,
            name: name.to_string(),
        })
    }

    async fn init(&mut self, invite_code: Option<&str>) -> Result<String> {
        let mut cmd = Command::new("cargo");
        cmd.arg("run")
            .arg("--")
            .arg("init")
            .arg(&self.path)
            .arg("--device-name")
            .arg(&self.name);

        if let Some(code) = invite_code {
            cmd.arg("--join").arg(code);
        }

        let output = cmd.output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Init failed: {}", stderr);
        }

        Ok(stdout.to_string())
    }

    async fn get_invite_code(&self) -> Result<String> {
        let output = Command::new("cargo")
            .arg("run")
            .arg("--")
            .arg("invite")
            .arg(&self.path)
            .output()?;

        let stdout = String::from_utf8_lossy(&output.stdout);

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Invite failed: {}", stderr);
        }

        let lines: Vec<&str> = stdout.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if line.contains("Invite Code") && i + 3 < lines.len() {
                return Ok(lines[i + 3].trim().to_string());
            }
        }

        anyhow::bail!("Could not extract invite code from output")
    }

    async fn start_sync(&mut self) -> Result<()> {
        let mut child = Command::new("cargo")
            .arg("run")
            .arg("--")
            .arg("sync")
            .arg(&self.path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        sleep(Duration::from_secs(2)).await;

        if let Ok(Some(status)) = child.try_wait() {
            anyhow::bail!("Sync process exited immediately with status: {:?}", status);
        }

        self.process = Some(child);
        Ok(())
    }

    fn stop(&mut self) -> Result<()> {
        if let Some(mut process) = self.process.take() {
            process.kill()?;
            process.wait()?;
        }
        Ok(())
    }

    fn create_file(&self, name: &str, content: &str) -> Result<()> {
        let file_path = self.path.join(name);
        fs::write(file_path, content)?;
        Ok(())
    }

    fn file_exists(&self, name: &str) -> bool {
        self.path.join(name).exists()
    }

    fn read_file(&self, name: &str) -> Result<String> {
        let file_path = self.path.join(name);
        Ok(fs::read_to_string(file_path)?)
    }

    fn create_dir(&self, name: &str) -> Result<()> {
        fs::create_dir_all(self.path.join(name))?;
        Ok(())
    }
}

impl Drop for TestNode {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[tokio::test]
async fn test_basic_file_sync() -> Result<()> {
    println!("Starting basic file sync test...");

    let mut node1 = TestNode::new("device1")?;
    let mut node2 = TestNode::new("device2")?;

    println!("Initializing node1...");
    node1.init(None).await?;

    println!("Getting invite code from node1...");
    let invite_code = node1.get_invite_code().await?;
    println!("Invite code: {}", invite_code);

    println!("Initializing node2 with invite code...");
    node2.init(Some(&invite_code)).await?;

    println!("Starting sync on both nodes...");
    node1.start_sync().await?;
    node2.start_sync().await?;

    sleep(Duration::from_secs(3)).await;

    println!("Creating test file on node1...");
    node1.create_file("test.txt", "Hello from node1")?;

    sleep(Duration::from_secs(5)).await;

    println!("Checking if file synced to node2...");
    assert!(node2.file_exists("test.txt"), "File should be synced to node2");
    assert_eq!(node2.read_file("test.txt")?, "Hello from node1");

    println!("Creating another file on node2...");
    node2.create_file("test2.txt", "Hello from node2")?;

    sleep(Duration::from_secs(5)).await;

    println!("Checking if file synced to node1...");
    assert!(node1.file_exists("test2.txt"), "File should be synced to node1");
    assert_eq!(node1.read_file("test2.txt")?, "Hello from node2");

    println!("Basic file sync test passed!");
    Ok(())
}

#[tokio::test]
async fn test_directory_sync() -> Result<()> {
    println!("Starting directory sync test...");

    let mut node1 = TestNode::new("device1")?;
    let mut node2 = TestNode::new("device2")?;

    node1.init(None).await?;
    let invite_code = node1.get_invite_code().await?;
    node2.init(Some(&invite_code)).await?;

    node1.start_sync().await?;
    node2.start_sync().await?;

    sleep(Duration::from_secs(3)).await;

    println!("Creating directory structure on node1...");
    node1.create_dir("subdir")?;
    node1.create_file("subdir/nested.txt", "Nested content")?;

    sleep(Duration::from_secs(5)).await;

    println!("Checking if directory synced to node2...");
    assert!(node2.file_exists("subdir/nested.txt"), "Nested file should be synced");
    assert_eq!(node2.read_file("subdir/nested.txt")?, "Nested content");

    println!("Directory sync test passed!");
    Ok(())
}

#[tokio::test]
async fn test_file_update_sync() -> Result<()> {
    println!("Starting file update sync test...");

    let mut node1 = TestNode::new("device1")?;
    let mut node2 = TestNode::new("device2")?;

    node1.init(None).await?;
    let invite_code = node1.get_invite_code().await?;
    node2.init(Some(&invite_code)).await?;

    node1.start_sync().await?;
    node2.start_sync().await?;

    sleep(Duration::from_secs(3)).await;

    println!("Creating initial file on node1...");
    node1.create_file("update.txt", "Initial content")?;

    sleep(Duration::from_secs(5)).await;

    assert!(node2.file_exists("update.txt"));

    println!("Updating file on node1...");
    node1.create_file("update.txt", "Updated content")?;

    sleep(Duration::from_secs(5)).await;

    println!("Checking if update synced to node2...");
    assert_eq!(node2.read_file("update.txt")?, "Updated content");

    println!("File update sync test passed!");
    Ok(())
}