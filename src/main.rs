//! Main entry point for the deduplicating FUSE filesystem. 
//!
//! This binary mounts the filesystem at a specified mountpoint and handles
//! command-line arguments for configuration. 

use anyhow::Result;
use clap::Parser;
use log::{error, info};
use std::path::PathBuf;

use dedup_fuse::{Config, DedupFilesystem};

/// Command-line arguments for the deduplicating FUSE filesystem
#[derive(Parser, Debug)]
#[command(
    name = "dedup-fuse",
    version,
    about = "A deduplicating FUSE filesystem with compression and encryption",
    long_about = None
)]
struct Args {
    /// Path to the storage directory
    #[arg(short, long, value_name = "DIR")]
    storage: PathBuf,

    /// Mountpoint for the FUSE filesystem
    #[arg(short, long, value_name = "DIR")]
    mountpoint: PathBuf,

    /// Encryption key (64 hex characters = 32 bytes)
    #[arg(short, long, value_name = "HEX")]
    key: String,

    /// Enable auto-unmount on process exit
    #[arg(long, default_value_t = true)]
    auto_unmount: bool,

    /// Enable read-only mode
    #[arg(long, default_value_t = false)]
    read_only: bool,

    /// Allow other users to access the filesystem
    #[arg(long, default_value_t = false)]
    allow_other: bool,

    /// Disable compression
    #[arg(long, default_value_t = false)]
    no_compression: bool,

    /// Compression level (1-22, default: 3)
    #[arg(long, default_value_t = 3)]
    compression_level:  i32,

    /// Chunking strategy (fixed, content-defined, fastcdc)
    #[arg(long, default_value = "fastcdc")]
    chunking: String,

    /// Average chunk size in KB (default: 16)
    #[arg(long, default_value_t = 16)]
    chunk_size: usize,

    /// Cache size in MB (default: 256)
    #[arg(long, default_value_t = 256)]
    cache_size: u64,

    /// Number of storage shards (default: 256)
    #[arg(long, default_value_t = 256)]
    shards: usize,

    /// Enable debug logging
    #[arg(short, long, default_value_t = false)]
    debug: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();

    // Initialize logger
    if args.debug {
        env_logger::Builder::from_default_env()
            .filter_level(log::LevelFilter:: Debug)
            .init();
    } else {
        env_logger::Builder::from_default_env()
            .filter_level(log::LevelFilter::Info)
            .init();
    }

    info!("Starting dedup-fuse v{}", dedup_fuse::VERSION);

    // Parse and validate encryption key
    let key = hex::decode(&args.key).map_err(|e| {
        error!("Invalid hex-encoded key: {}", e);
        anyhow::anyhow!("Invalid hex-encoded key:  {}", e)
    })?;

    if key.len() != 32 {
        error!("Key must be exactly 32 bytes (64 hex characters)");
        anyhow::bail!("Key must be exactly 32 bytes (64 hex characters)");
    }

    // Parse chunking strategy
    let chunking = match args.chunking.to_lowercase().as_str() {
        "fixed" => dedup_fuse::ChunkingStrategy::Fixed,
        "content-defined" => dedup_fuse::ChunkingStrategy::ContentDefined,
        "fastcdc" => dedup_fuse::ChunkingStrategy:: FastCDC,
        _ => {
            error!("Invalid chunking strategy: {}", args.chunking);
            anyhow::bail! ("Invalid chunking strategy: {}", args.chunking);
        }
    };

    // Create configuration
    let mut config = Config::default();

    // Storage config
    config.storage.path = args.storage. clone();
    config.storage. num_shards = args.shards;

    // Crypto config
    config.crypto.enabled = true;
    config.crypto.key = key;

    // Compression config
    config.compression.enabled = !args. no_compression;
    config. compression.level = args.compression_level;

    // Cache config
    config.cache.max_size = args.cache_size * 1024 * 1024;

    // Dedup config
    config.dedup.chunking = chunking;
    config.dedup.avg_chunk_size = args.chunk_size * 1024;
    config.dedup.min_chunk_size = config.dedup.avg_chunk_size / 4;
    config.dedup.max_chunk_size = config.dedup.avg_chunk_size * 4;

    // Filesystem config
    config.filesystem.read_only = args.read_only;
    config.filesystem.allow_other = args.allow_other;
    config.filesystem.auto_unmount = args.auto_unmount;

    // Validate configuration
    config.validate().map_err(|e| {
        error!("Invalid configuration: {}", e);
        anyhow::anyhow!("Invalid configuration: {}", e)
    })?;

    info!("Storage directory: {}", args.storage.display());
    info!("Mountpoint: {}", args.mountpoint.display());
    info!("Compression:  {}", if config.compression.enabled { "enabled" } else { "disabled" });
    info!("Chunking strategy: {:?}", chunking);
    info!("Average chunk size: {} KB", args.chunk_size);
    info!("Cache size: {} MB", args.cache_size);
    info!("Read-only: {}", args.read_only);

    // Create storage directory if it doesn't exist
    if ! args.storage.exists() {
        info!("Creating storage directory: {}", args.storage.display());
        std::fs::create_dir_all(&args.storage)?;
    }

    // Create and mount filesystem
    info!("Initializing filesystem...");
    let fs = DedupFilesystem::new(config).map_err(|e| {
        error!("Failed to create filesystem: {}", e);
        anyhow::anyhow! ("Failed to create filesystem: {}", e)
    })?;

    info!("Mounting filesystem at {}...", args.mountpoint. display());
    fs.mount(&args.mountpoint).map_err(|e| {
        error!("Failed to mount filesystem: {}", e);
        anyhow::anyhow! ("Failed to mount filesystem: {}", e)
    })?;

    info!("Filesystem unmounted successfully");
    Ok(())
}