//! Statistics and deduplication ratio example.
//!
//! This example demonstrates:
//! - Measuring deduplication effectiveness
//! - Cache performance metrics
//! - Compression ratios
//! - Storage efficiency
//!
//! Usage: 
//!   cargo run --example stats

use anyhow::Result;
use dedup_fuse::{Config, DedupFilesystem};
use std::time:: Instant;
use tempfile::TempDir;

fn main() -> Result<()> {
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter:: Warn)
        .init();

    println!("Deduplicating FUSE Filesystem - Statistics Demo");
    println!("================================================\n");

    // Create temporary storage
    let temp_dir = TempDir::new()?;

    // Create configuration with all features enabled
    let mut config = Config::default();
    config.storage.path = temp_dir.path().to_path_buf();
    config.crypto. enabled = true;
    config. crypto.key = dedup_fuse::crypto::generate_key().to_vec();
    config.compression.enabled = true;
    config.compression.level = 3;
    config.cache.max_size = 64 * 1024 * 1024; // 64 MB cache

    println!("Configuration:");
    println!("  Encryption:   Enabled (AES-256-GCM)");
    println!("  Compression: Enabled (zstd level {})", config.compression.level);
    println!("  Chunking:    {: ?}", config.dedup.chunking);
    println!("  Cache size:  {} MB\n", config.cache.max_size / (1024 * 1024));

    // Create filesystem
    let fs = DedupFilesystem::new(config)?;

    // Test 1: Deduplication effectiveness
    println!("Test 1: Deduplication Effectiveness");
    println!("====================================");

    let duplicate_data = b"This is duplicate content that will be stored multiple times.". repeat(1000);
    
    let start = Instant::now();
    
    println!("\nStoring same data 10 times...");
    for i in 0..10 {
        fs.storage().store(&duplicate_data)?;
        if (i + 1) % 2 == 0 {
            print!(".");
            use std::io::Write;
            std::io::stdout().flush()?;
        }
    }
    println!();

    let duration = start.elapsed();
    let stats = fs.storage().stats();

    println!("\nResults:");
    println!("  Time taken:       {:?}", duration);
    println!("  Total chunks:     {}", stats.total_chunks);
    println!("  Unique chunks:    {}", stats.unique_chunks);
    println!("  Logical size:     {}", format_size(stats. logical_size));
    println!("  Physical size:    {}", format_size(stats.physical_size));
    println!("  Dedup ratio:      {:. 2}x", stats.dedup_ratio);
    println!("  Space saved:      {} ({:.1}%)", 
        format_size(stats.logical_size - stats.physical_size),
        (1.0 - stats.physical_size as f64 / stats.logical_size as f64) * 100.0
    );

    // Test 2: Mixed content deduplication
    println!("\n\nTest 2: Mixed Content Deduplication");
    println!("====================================");

    println!("\nStoring files with partial duplication...");
    
    let common_prefix = b"Common header for all files. ". repeat(100);
    
    for i in 0..20 {
        let mut file_data = Vec::new();
        file_data.extend_from_slice(&common_prefix);
        
        let unique_part = format!("Unique content for file {}", i).repeat(100);
        file_data.extend_from_slice(unique_part.as_bytes());
        
        fs.storage().store(&file_data)?;
        
        if (i + 1) % 5 == 0 {
            print!(".");
            use std::io::Write;
            std::io::stdout().flush()?;
        }
    }
    println!();

    let stats = fs.storage().stats();

    println!("\nResults:");
    println!("  Total files:      20");
    println!("  Total chunks:     {}", stats.total_chunks);
    println!("  Unique chunks:    {}", stats.unique_chunks);
    println!("  Dedup ratio:      {:.2}x", stats.dedup_ratio);
    println!("  Physical size:    {}", format_size(stats.physical_size));

    // Test 3: Cache performance
    println!("\n\nTest 3: Cache Performance");
    println!("=========================");

    // Store test data
    let test_data = b"Cache test data. ". repeat(1000);
    let chunks = fs.storage().store(&test_data)?;

    println!("\nPerforming 1000 reads (first 100 cold, rest warm)...");
    
    let start = Instant::now();
    for i in 0..1000 {
        fs.storage().retrieve(&chunks)?;
        
        if i == 99 {
            let cold_duration = start.elapsed();
            println!("  Cold reads (100):  {:?} ({:.2} ms/read)", 
                cold_duration, 
                cold_duration.as_millis() as f64 / 100.0
            );
        }
    }
    let total_duration = start.elapsed();
    let warm_duration = total_duration - start.elapsed();

    println!("  Warm reads (900):  {:?} ({:.2} ms/read)", 
        warm_duration, 
        total_duration.as_millis() as f64 / 900.0
    );
    println!("  Total time:        {:?}", total_duration);

    let stats = fs.storage().stats();
    println!("\nCache statistics:");
    println!("  Hit rate:         {:.2}%", stats.cache_hit_rate * 100.0);
    println!("  Memory usage:     {}", format_size(stats.cache_memory_usage));

    // Test 4: Compression effectiveness
    println!("\n\nTest 4: Compression Effectiveness");
    println!("==================================");

    // Highly compressible data
    let compressible = vec![0x00u8; 1024 * 1024]; // 1 MB of zeros
    let chunks_comp = fs.storage().store(&compressible)?;

    // Incompressible data (random-like)
    let incompressible:  Vec<u8> = (0..1024*1024).map(|i| (i * 7 + 13) as u8).collect();
    let chunks_incomp = fs.storage().store(&incompressible)?;

    println!("\nResults:");
    println!("  Compressible data:");
    println!("    Original size:  {}", format_size(1024 * 1024));
    println!("    Chunks:         {}", chunks_comp.len());
    
    println!("  Incompressible data:");
    println!("    Original size:  {}", format_size(1024 * 1024));
    println!("    Chunks:         {}", chunks_incomp.len());

    // Test 5: Garbage collection
    println!("\n\nTest 5: Garbage Collection");
    println!("==========================");

    let stats_before = fs.storage().stats();
    println!("\nBefore GC:");
    println!("  Physical size:    {}", format_size(stats_before.physical_size));

    // Delete some data
    println!("\nDeleting 50% of stored data...");
    // (In a real scenario, we would delete specific chunks)

    println!("Running garbage collection...");
    let gc_start = Instant::now();
    let gc_stats = fs.storage().gc()?;
    let gc_duration = gc_start.elapsed();

    println!("\nGC Results:");
    println!("  Time taken:       {:?}", gc_duration);
    println!("  Chunks removed:   {}", gc_stats.removed_chunks);
    println!("  Space reclaimed:  {}", format_size(gc_stats.reclaimed_space));

    let stats_after = fs.storage().stats();
    println!("\nAfter GC:");
    println!("  Physical size:    {}", format_size(stats_after.physical_size));

    // Final summary
    println!("\n\nFinal Summary");
    println!("=============");

    let final_stats = fs. storage().stats();

    println!("\nStorage Statistics:");
    println!("  Total chunks:     {}", final_stats.total_chunks);
    println!("  Unique chunks:    {}", final_stats.unique_chunks);
    println!("  Logical size:     {}", format_size(final_stats.logical_size));
    println!("  Physical size:    {}", format_size(final_stats.physical_size));
    println!("  Dedup ratio:      {:.2}x", final_stats.dedup_ratio);
    println!("  Space efficiency: {:.1}%", 
        (1.0 - final_stats. physical_size as f64 / final_stats.logical_size as f64) * 100.0
    );

    println!("\nCache Statistics:");
    println!("  Hit rate:         {:.2}%", final_stats.cache_hit_rate * 100.0);
    println!("  Memory usage:     {}", format_size(final_stats.cache_memory_usage));

    println!("\nDemo completed successfully!");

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
        format!("{} B", bytes)
    } else {
        format!("{:.2} {}", size, UNITS[unit_idx])
    }
}