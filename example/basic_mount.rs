//! Basic example of mounting the deduplicating filesystem.
//! 
//! This example demonstrates: 
//! - Creating a filesystem configuration
//! - Generating an encryption key
//! - Mounting the filesystem at a mountpoint
//! 
//! Usage:
//!   cargo run --example basic_mount -- --storage ./storage --mountpoint ./mnt

use anyhow::Result;
use clap::Parser;
use dedup_fuse::{Config, DedupFilesystem};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "basic_mount")]
#[command(about = "Basic deduplicating filesystem mount example")]
struct Args {
    /// Storage directory path
    #[arg(short, long, default_value = "./storage")]
    storage: PathBuf,

    /// Mountpoint path
    #[arg(short, long, default_value = "./mnt")]
    mountpoint: PathBuf,

    /// Disable encryption (not recommended for production)
    #[arg(long)]
    no_encryption: bool,

    /// Disable compression
    #[arg(long)]
    no_compression: bool,

    /// Enable debug logging
    #[arg(short, long)]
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
            .filter_level(log::LevelFilter:: Info)
            .init();
    }

    println!("Deduplicating FUSE Filesystem - Basic Mount Example");
    println!("====================================================\n");

    // Create storage directory if it doesn't exist
    if !args.storage.exists() {
        println!("Creating storage directory: {}", args.storage.display());
        std::fs::create_dir_all(&args.storage)?;
    }

    // Create mountpoint if it doesn't exist
    if ! args.mountpoint.exists() {
        println!("Creating mountpoint: {}", args.mountpoint. display());
        std::fs::create_dir_all(&args. mountpoint)?;
    }

    // Create configuration
    let mut config = Config::default();
    config.storage. path = args.storage. clone();

    // Configure encryption
    if args.no_encryption {
        println!("WARNING: Encryption is disabled!");
        config.crypto.enabled = false;
    } else {
        // Generate a random encryption key
        let key = dedup_fuse::crypto::generate_key();
        config.crypto.key = key. to_vec();
        
        println!("Encryption:  ENABLED (AES-256-GCM)");
        println!("Key: {} (randomly generated)", hex::encode(&key));
        println!("IMPORTANT: Save this key to decrypt your data later!\n");
    }

    // Configure compression
    if args.no_compression {
        config.compression.enabled = false;
        println!("Compression: DISABLED");
    } else {
        config.compression.enabled = true;
        config.compression.level = 3;
        println!("Compression: ENABLED (zstd level 3)");
    }

    // Configure deduplication
    println!("Deduplication:  ENABLED (FastCDC chunking)");
    println!("Chunk size: {} KB (avg)", config.dedup.avg_chunk_size / 1024);

    // Validate configuration
    config.validate()?;

    println!("\nConfiguration:");
    println!("  Storage:      {}", args.storage.display());
    println!("  Mountpoint:  {}", args.mountpoint.display());
    println!("  Shards:      {}", config.storage.num_shards);
    println!("  Cache size:  {} MB", config.cache. max_size / (1024 * 1024));

    // Create filesystem
    println!("\nInitializing filesystem...");
    let fs = DedupFilesystem:: new(config)?;

    println!("Filesystem initialized successfully!");
    println!("\nMounting at {}...", args.mountpoint.display());
    println!("Press Ctrl+C to unmount\n");

    // Mount the filesystem (this blocks until unmount)
    fs.mount(&args.mountpoint)?;

    println!("Filesystem unmounted successfully!");

    Ok(())
}