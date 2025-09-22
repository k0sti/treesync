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

        #[arg(long)]
        host: Option<String>,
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
        Commands::Invite { path, host } => {
            invite_command(path, host).await?;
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

        let (namespace, remote_node_id, addr) = SyncEngine::parse_invite_code(&invite_code)?;

        let mut config = Config::new(abs_path.clone(), device_name);
        config.namespace_key = hex::encode(&namespace);

        // Save initial peer info
        if let Some(socket_addr) = addr {
            config.initial_peers.push(format!("{}@{}", remote_node_id, socket_addr));
        } else {
            config.initial_peers.push(remote_node_id.to_string());
        }

        let mut engine = SyncEngine::new(config).await?;
        engine.init_folder().await?;

        println!("\n✓ Connected to sync group");

        // Save peer info for later connection
        if let Some(socket_addr) = addr {
            println!("Will connect to peer: {} at {}", remote_node_id, socket_addr);
        } else {
            println!("Will connect to peer: {} (using discovery)", remote_node_id);
        }

        println!("\nTo start syncing: treesync sync");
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

    let mut engine = SyncEngine::new(config.clone()).await?;

    // Connect to initial peers from config
    for peer_info in &config.initial_peers {
        if let Some((peer_id, addr)) = peer_info.split_once('@') {
            let peer_id = peer_id.parse()?;
            let socket_addr = addr.parse()?;
            println!("Connecting to saved peer: {} at {}", peer_id, socket_addr);
            if let Err(e) = engine.connect_to_peer_direct(peer_id, socket_addr).await {
                println!("Warning: Could not connect to {}: {}", peer_id, e);
            }
        } else {
            let peer_id = peer_info.parse()?;
            println!("Connecting to saved peer: {} (using discovery)", peer_id);
            if let Err(e) = engine.connect_to_peer(peer_id).await {
                println!("Warning: Could not connect to {}: {}", peer_id, e);
            }
        }
    }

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

async fn invite_command(path: PathBuf, host: Option<String>) -> Result<()> {
    let abs_path = path.canonicalize().unwrap_or(path);
    let config = Config::load(&abs_path)
        .await
        .context("Sync folder not initialized. Run 'treesync init' first")?;

    let engine = SyncEngine::new(config).await?;
    let mut invite_code = engine.get_invite_code();

    // If host is provided, replace the address part
    if let Some(hostname) = host {
        let parts: Vec<&str> = invite_code.split('_').collect();
        if parts.len() == 3 {
            let port = engine.endpoint.bound_sockets()
                .iter()
                .next()
                .map(|a| a.port())
                .unwrap_or(0);

            invite_code = format!("{}_{}_{}:{}",
                parts[0], parts[1], hostname, port);
        }
    }

    println!("🎫 Invite Code");
    println!("══════════════");
    println!();
    println!("{}", invite_code);
    println!();
    println!("Share this code with other devices to join this sync group.");
    println!();
    println!("To join on another device, run:");
    println!("  treesync init <path> --join \"{}\"", invite_code);
    println!();
    println!("Then start syncing:");
    println!("  treesync sync <path>");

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