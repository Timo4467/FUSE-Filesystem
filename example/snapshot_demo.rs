//!  Snapshot demonstration example. 
//!
//! This example demonstrates:
//! - Storing files in the filesystem
//! - Creating snapshots
//! - Listing snapshots
//! - Copy-on-Write functionality
//!
//! Usage: 
//!   cargo run --example snapshot_demo

use anyhow::Result;
use dedup_fuse::{Config, DedupFilesystem};
use tempfile::TempDir;

fn main() -> Result<()> {
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter:: Info)
        .init();

    println!("Deduplicating FUSE Filesystem - Snapshot Demo");
    println!("==============================================\n");

    // Create temporary storage
    let temp_dir = TempDir::new()?;
    println!("Using temporary storage: {}", temp_dir.path().display());

    // Create configuration
    let mut config = Config:: default();
    config.storage. path = temp_dir.path().to_path_buf();
    config.crypto.enabled = false; // Disable for demo simplicity
    config.compression.enabled = true;

    // Create filesystem
    println!("Creating filesystem...");
    let fs = DedupFilesystem:: new(config)?;

    println!("Filesystem created!\n");

    // Store some initial data
    println!("Step 1: Storing initial files");
    println!("------------------------------");

    let file1 = b"This is the first file with some content. ". repeat(100);
    let file2 = b"This is the second file with different content.".repeat(100);
    let file3 = b"This is the third file. ".repeat(100);

    let chunks1 = fs.storage().store(&file1)?;
    let chunks2 = fs.storage().store(&file2)?;
    let chunks3 = fs.storage().store(&file3)?;

    println!("  Stored file1:  {} chunks", chunks1.len());
    println!("  Stored file2: {} chunks", chunks2.len());
    println!("  Stored file3: {} chunks", chunks3.len());

    let stats = fs.storage().stats();
    println!("\nStorage stats:");
    println!("  Total chunks:    {}", stats.total_chunks);
    println!("  Unique chunks:   {}", stats.unique_chunks);
    println!("  Dedup ratio:    {:.2}x", stats.dedup_ratio);
    println!("  Physical size:  {}", format_size(stats.physical_size));

    // Create first snapshot
    println!("\nStep 2: Creating snapshot 'baseline'");
    println!("-------------------------------------");

    let snap1_id = fs.snapshots().create(
        "baseline".to_string(),
        1, // root inode
        "Initial state with 3 files".to_string(),
    )?;

    println!("  Snapshot created with ID: {}", snap1_id);

    // Store more data
    println!("\nStep 3: Adding more files");
    println!("-------------------------");

    let file4 = b"Fourth file added after snapshot.".repeat(100);
    let file5 = b"Fifth file, also new.".repeat(100);

    fs.storage().store(&file4)?;
    fs.storage().store(&file5)?;

    println!("  Added 2 new files");

    let stats = fs.storage().stats();
    println!("\nUpdated storage stats:");
    println!("  Total chunks:   {}", stats.total_chunks);
    println!("  Unique chunks:   {}", stats.unique_chunks);
    println!("  Dedup ratio:    {:.2}x", stats.dedup_ratio);

    // Create second snapshot
    println!("\nStep 4: Creating snapshot 'after-additions'");
    println!("-------------------------------------------");

    let snap2_id = fs.snapshots().create(
        "after-additions". to_string(),
        1,
        "After adding 2 more files".to_string(),
    )?;

    println!("  Snapshot created with ID: {}", snap2_id);

    // List all snapshots
    println!("\nStep 5: Listing all snapshots");
    println!("-----------------------------");

    let snapshots = fs.snapshots().list();
    println!("  Total snapshots: {}\n", snapshots.len());

    for snapshot in &snapshots {
        println!("  Snapshot:  {}", snapshot.name);
        println!("    ID:           {}", snapshot.id);
        println!("    Created:     {}", format_timestamp(snapshot.created_at));
        println!("    Description: {}", snapshot.description);
        println!("    Read-only:   {}", snapshot. read_only);
        println!();
    }

    // Demonstrate Copy-on-Write
    println! ("Step 6: Demonstrating Copy-on-Write");
    println!("------------------------------------");

    let cow_manager = fs.snapshots().cow_manager();

    // Mark some chunks for CoW
    let hash1 = [1u8; 32];
    let hash2 = [2u8; 32];

    cow_manager.mark_cow(1, 0, hash1)?;
    cow_manager.mark_cow(1, 1, hash2)?;

    println!("  Marked 2 chunks for CoW tracking");

    // Simulate modification
    let modified_hash = [99u8; 32];
    cow_manager.mark_modified(1, 0, modified_hash)?;

    println!("  Modified chunk 0");

    let cow_stats = cow_manager.stats();
    println!("\nCoW stats:");
    println!("  Total entries:    {}", cow_stats.total_entries);
    println!("  Modified entries:  {}", cow_stats.modified_entries);

    // Retrieve snapshot by name
    println!("\nStep 7: Retrieving snapshot by name");
    println!("------------------------------------");

    let snapshot = fs.snapshots().get_by_name("baseline")?;
    println!("  Found snapshot:  {}", snapshot.name);
    println!("  Created at:     {}", format_timestamp(snapshot. created_at));

    // Delete a snapshot
    println!("\nStep 8: Deleting a snapshot");
    println!("---------------------------");

    fs.snapshots().delete(snap1_id)?;
    println!("  Deleted snapshot ID: {}", snap1_id);

    let remaining = fs.snapshots().list();
    println!("  Remaining snapshots: {}", remaining.len());

    // Final stats
    println!("\nFinal Statistics");
    println!("================");

    let final_stats = fs. storage().stats();
    println!("Storage:");
    println!("  Total chunks:     {}", final_stats.total_chunks);
    println!("  Unique chunks:    {}", final_stats.unique_chunks);
    println!("  Logical size:     {}", format_size(final_stats.logical_size));
    println!("  Physical size:    {}", format_size(final_stats.physical_size));
    println!("  Dedup ratio:      {:.2}x", final_stats.dedup_ratio);
    println!("  Space saved:      {}", format_size(final_stats.logical_size - final_stats.physical_size));
    println!("  Cache hit rate:   {:.2}%", final_stats.cache_hit_rate * 100.0);

    println!("\nSnapshot demo completed successfully!");

    Ok(())
}

fn format_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;

    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }

    if unit_idx == 0 {
        format! ("{} B", bytes)
    } else {
        format!("{:.2} {}", size, UNITS[unit_idx])
    }
}

fn format_timestamp(timestamp: u64) -> String {
    use std::time::{SystemTime, UNIX_EPOCH, Duration};

    let system_time = UNIX_EPOCH + Duration::from_secs(timestamp);
    
    // Simple formatting (in production, use chrono or similar)
    format!("{: ? }", system_time)
}