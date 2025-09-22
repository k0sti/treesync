use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use treesync::{Config, SyncEngine};

#[derive(Parser)]
#[command(name = "treesync")]
#[command(author, version, about = "P2P file synchronization tool", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Init {
        path: PathBuf,

        #[arg(long)]
        join: Option<String>,

        #[arg(long, default_value = "default-device")]
        device_name: String,
    },

    Sync {
        #[arg(default_value = ".")]
        path: PathBuf,

        #[arg(long)]
        connect: Option<String>,
    },

    Invite {
        #[arg(default_value = ".")]
        path: PathBuf,
    },

    Status {
        #[arg(default_value = ".")]
        path: PathBuf,
    },

    Connect {
        #[arg(default_value = ".")]
        path: PathBuf,

        peer_id: String,

        #[arg(long)]
        addr: Option<String>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Init { path, join, device_name } => {
            init_command(path, join, device_name).await?;
        }
        Commands::Sync { path, connect } => {
            sync_command(path, connect).await?;
        }
        Commands::Invite { path } => {
            invite_command(path).await?;
        }
        Commands::Status { path } => {
            status_command(path).await?;
        }
        Commands::Connect { path, peer_id, addr } => {
            connect_command(path, peer_id, addr).await?;
        }
    }

    Ok(())
}

async fn init_command(path: PathBuf, join: Option<String>, device_name: String) -> Result<()> {
    let abs_path = path.canonicalize().unwrap_or(path);

    if let Some(invite_code) = join {
        println!("Joining existing sync group...");
        println!("Device name: {}", device_name);

        let (namespace, remote_node_id) = SyncEngine::parse_invite_code(&invite_code)?;

        let mut config = Config::new(abs_path.clone(), device_name);
        config.namespace_key = hex::encode(&namespace);

        let mut engine = SyncEngine::new(config).await?;
        engine.init_folder().await?;

        println!("\n✓ Connected to sync group");
        println!("Connecting to peer: {}", remote_node_id);

        engine.connect_to_peer(remote_node_id).await?;

        println!("\nInitial sync complete!");
        println!("To continue syncing: treesync sync");
    } else {
        println!("Welcome to treesync!");
        println!("\nSetting up new sync folder: {:?}", abs_path);
        println!("Device name: {}", device_name);

        let config = Config::new(abs_path.clone(), device_name);
        let mut engine = SyncEngine::new(config).await?;
        engine.init_folder().await?;

        println!("\nYour sync folder is ready!");
        println!("To invite others, run: treesync invite");
        println!("\nTo start syncing: treesync sync");
    }

    Ok(())
}

async fn sync_command(path: PathBuf, connect: Option<String>) -> Result<()> {
    let abs_path = path.canonicalize().unwrap_or(path);
    let config = Config::load(&abs_path)
        .await
        .context("Sync folder not initialized. Run 'treesync init' first")?;

    println!("Starting sync engine...");

    let mut engine = SyncEngine::new(config).await?;

    if let Some(peer_info) = connect {
        let parts: Vec<&str> = peer_info.split('@').collect();
        if parts.len() == 2 {
            let peer_id = parts[0].parse::<iroh::NodeId>()
                .context("Invalid peer ID")?;
            let addr = parts[1].parse::<std::net::SocketAddr>()
                .context("Invalid socket address")?;

            println!("Connecting to peer {} at {}", peer_id, addr);
            engine.connect_to_peer_direct(peer_id, addr).await?;
        } else {
            anyhow::bail!("Connect format should be: PEER_ID@IP:PORT");
        }
    }

    engine.start_sync().await?;

    Ok(())
}

async fn invite_command(path: PathBuf) -> Result<()> {
    let abs_path = path.canonicalize().unwrap_or(path);
    let config = Config::load(&abs_path)
        .await
        .context("Sync folder not initialized. Run 'treesync init' first")?;

    let engine = SyncEngine::new(config).await?;
    let invite_code = engine.get_invite_code();

    println!("🎫 Invite Code");
    println!("══════════════");
    println!();
    println!("{}", invite_code);
    println!();
    println!("Share this code with other devices to join this sync group.");
    println!("The invite expires in 24 hours.");
    println!();
    println!("To join on another device, run:");
    println!("  treesync init --join \"{}\"", invite_code);

    Ok(())
}

async fn status_command(path: PathBuf) -> Result<()> {
    let abs_path = path.canonicalize().unwrap_or(path);
    let config = Config::load(&abs_path)
        .await
        .context("Sync folder not initialized. Run 'treesync init' first")?;

    let engine = SyncEngine::new(config).await?;
    engine.show_status().await?;

    Ok(())
}

async fn connect_command(path: PathBuf, peer_id_str: String, addr: Option<String>) -> Result<()> {
    let abs_path = path.canonicalize().unwrap_or(path);
    let config = Config::load(&abs_path)
        .await
        .context("Sync folder not initialized. Run 'treesync init' first")?;

    let mut engine = SyncEngine::new(config).await?;

    let peer_id = peer_id_str.parse::<iroh::NodeId>()
        .context("Invalid peer ID")?;

    if let Some(addr_str) = addr {
        let socket_addr = addr_str.parse::<std::net::SocketAddr>()
            .context("Invalid socket address")?;

        println!("Connecting to {} at {}", peer_id, socket_addr);
        engine.connect_to_peer_direct(peer_id, socket_addr).await?;
    } else {
        println!("Connecting to {} (using discovery)", peer_id);
        engine.connect_to_peer(peer_id).await?;
    }

    println!("Connection established!");
    Ok(())
}