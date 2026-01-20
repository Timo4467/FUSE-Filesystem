# Deduplicating FUSE Filesystem

A high-performance, production-ready FUSE filesystem implementation with built-in deduplication, compression, and encryption capabilities.

## Author

**Timo Werninghaus**  
Email: Timo.werninghaus@werit-solutions.com

## Overview

This project implements a userspace filesystem using FUSE (Filesystem in Userspace) with advanced features including content-based deduplication, transparent compression using Zstandard, and AES-256-GCM encryption. The filesystem is designed for enterprise environments requiring efficient storage utilization while maintaining data security and integrity.

## Key Features

- **Content-Based Deduplication**: Eliminates duplicate data blocks using BLAKE3 hashing
- **Transparent Compression**: Automatic compression using Zstandard with adaptive compression ratios
- **AES-256-GCM Encryption**: Military-grade encryption with authenticated encryption
- **Multiple Chunking Strategies**: Fixed-size, content-defined, and FastCDC chunking algorithms
- **Copy-on-Write Snapshots**: Point-in-time filesystem snapshots for backup and recovery
- **Thread-Safe Architecture**: Concurrent access support with fine-grained locking
- **LRU Caching**: Multi-level caching for metadata and data blocks
- **Sharded Storage Backend**: Parallel I/O operations through storage sharding

## Architecture

The filesystem is organized in the following layers:

1. **FUSE Layer**: Handles FUSE protocol and translates to filesystem operations
2. **Filesystem Layer**: Manages inodes, directories, and file operations
3. **Snapshot Layer**: Implements Copy-on-Write snapshots
4. **Cache Layer**: Multi-level LRU caching for performance optimization
5. **Deduplication Layer**: Chunks data and performs content-based deduplication
6. **Compression Layer**: Compresses/decompresses data transparently
7. **Encryption Layer**: Encrypts/decrypts data at rest
8. **Storage Layer**: Content-addressable storage backend with sharding
9. **Index Layer**: B-Tree and hash-based indexing for fast lookups

## System Requirements

### Runtime Requirements

- Linux kernel 2.6.14 or later with FUSE support
- FUSE library version 3.x
- Minimum 512 MB RAM (2 GB recommended)
- Disk space for storage backend

### Development Requirements

- Rust 1.70.0 or later
- Cargo build system
- FUSE development libraries
- GCC or Clang compiler

## Installation

### Installing Dependencies

#### Ubuntu/Debian

```bash
sudo apt-get update
sudo apt-get install -y fuse3 libfuse3-dev pkg-config build-essential
```

#### Fedora/RHEL

```bash
sudo dnf install -y fuse3 fuse3-devel gcc
```

#### Arch Linux

```bash
sudo pacman -S fuse3
```

### Building from Source

```bash
# Clone the repository
git clone https://github.com/Timo4467/FUSE-Filesystem.git
cd FUSE-Filesystem

# Build the project
cargo build --release

# The binary will be available at target/release/dedup-fuse
```

### Installation

```bash
# Install to system (requires sudo)
sudo cargo install --path .

# Or copy the binary manually
sudo cp target/release/dedup-fuse /usr/local/bin/
```

## Configuration

### Command-Line Options

```
USAGE:
    dedup-fuse [OPTIONS] --storage <PATH> --mountpoint <PATH>

OPTIONS:
    -s, --storage <PATH>          Storage directory path
    -m, --mountpoint <PATH>       Mountpoint directory path
    -k, --key-file <PATH>         Path to encryption key file
    -p, --password <PASSWORD>     Password for key derivation
        --chunk-size <SIZE>       Average chunk size in KB [default: 8]
        --chunking <STRATEGY>     Chunking strategy: fixed, content-defined, fastcdc [default: fastcdc]
        --compression-level <N>   Compression level 1-22 [default: 3]
        --cache-size <SIZE>       Cache size in MB [default: 256]
        --no-compression          Disable compression
        --no-encryption           Disable encryption
        --read-only               Mount filesystem read-only
    -d, --debug                   Enable debug logging
    -h, --help                    Print help information
    -V, --version                 Print version information
```

### Configuration File

Create a configuration file at `~/.config/dedup-fuse/config.toml`:

```toml
[storage]
path = "/var/lib/dedup-fuse/storage"
num_shards = 16

[dedup]
chunking = "fastcdc"
min_chunk_size = 2048      # 2 KB
avg_chunk_size = 8192      # 8 KB
max_chunk_size = 16384     # 16 KB

[compression]
enabled = true
level = 3
min_size = 128
adaptive = true

[crypto]
enabled = true
# Key will be derived from password or loaded from key_file

[cache]
enabled = true
max_size = 268435456       # 256 MB
max_entries = 10000

[fuse]
allow_other = false
auto_unmount = true
```

## Usage

### Basic Usage

```bash
# Create storage and mount directories
mkdir -p /tmp/dedup-storage /tmp/dedup-mount

# Generate an encryption key
dedup-fuse generate-key > ~/.config/dedup-fuse/key.bin

# Mount the filesystem
dedup-fuse \
    --storage /tmp/dedup-storage \
    --mountpoint /tmp/dedup-mount \
    --key-file ~/.config/dedup-fuse/key.bin

# Use the filesystem
echo "Hello, World!" > /tmp/dedup-mount/test.txt
cat /tmp/dedup-mount/test.txt

# Unmount when done
fusermount3 -u /tmp/dedup-mount
```

### Using Password-Based Encryption

```bash
# Mount with password (will derive key using PBKDF2)
dedup-fuse \
    --storage /tmp/dedup-storage \
    --mountpoint /tmp/dedup-mount \
    --password "MySecurePassword123!"
```

### Read-Only Mode

```bash
# Mount in read-only mode
dedup-fuse \
    --storage /tmp/dedup-storage \
    --mountpoint /tmp/dedup-mount \
    --key-file ~/.config/dedup-fuse/key.bin \
    --read-only
```

### Advanced Configuration

```bash
# Custom chunking and compression settings
dedup-fuse \
    --storage /tmp/dedup-storage \
    --mountpoint /tmp/dedup-mount \
    --key-file ~/.config/dedup-fuse/key.bin \
    --chunking fastcdc \
    --chunk-size 16 \
    --compression-level 5 \
    --cache-size 512
```

## Testing

### Running All Tests

```bash
# Run all tests (unit + integration + doctests)
cargo test

# Run with verbose output
cargo test -- --nocapture

# Run specific test suite
cargo test --lib                    # Unit tests only
cargo test --test integration_tests # Integration tests only
cargo test --doc                    # Documentation tests only
```

### Running Unit Tests

```bash
# Run all unit tests
cargo test --lib

# Run specific module tests
cargo test --lib cache::
cargo test --lib compression::
cargo test --lib crypto::
cargo test --lib storage::
```

### Running Integration Tests

```bash
# Run all integration tests
cargo test --test integration_tests

# Run specific integration test
cargo test --test integration_tests concurrent_tests
cargo test --test integration_tests dedup_tests
cargo test --test integration_tests encryption_tests
```

### Running Benchmarks

```bash
# Run all benchmarks
cargo bench

# Run specific benchmark suite
cargo bench --bench compression_bench
cargo bench --bench crypto_bench
cargo bench --bench dedup_bench
cargo bench --bench filesystem_bench

# Generate benchmark report
cargo bench -- --save-baseline main
```

### Performance Testing

```bash
# Test filesystem operations
cd /path/to/mountpoint

# Write performance
dd if=/dev/zero of=test.dat bs=1M count=1024

# Read performance
dd if=test.dat of=/dev/null bs=1M

# Random I/O
fio --name=random-rw --ioengine=libaio --rw=randrw \
    --bs=4k --numjobs=4 --size=1G --runtime=60 --group_reporting
```

### Deduplication Testing

```bash
# Create duplicate files
for i in {1..100}; do
    cp file.txt duplicate_$i.txt
done

# Check deduplication statistics
# (Implementation-specific - would require stats command)
```

## Performance Benchmarks

Typical performance characteristics on modern hardware:

### Compression Performance

| Level | Compression Speed | Decompression Speed | Ratio |
|-------|------------------|---------------------|-------|
| 1     | 3.8 GiB/s       | 3.7 GiB/s          | 2.5x  |
| 3     | 2.5 GiB/s       | 3.7 GiB/s          | 3.2x  |
| 5     | 618 MiB/s       | 3.7 GiB/s          | 3.8x  |
| 10    | 80 MiB/s        | 3.7 GiB/s          | 4.5x  |

### Encryption Performance

| Operation | Throughput |
|-----------|-----------|
| Encryption | 2.5 GiB/s |
| Decryption | 2.5 GiB/s |

### Deduplication

- Hash computation (BLAKE3): ~5 GiB/s
- Typical deduplication ratio: 2-10x (workload dependent)

## Security Considerations

### Encryption

- AES-256-GCM provides authenticated encryption
- Unique nonces generated for each encryption operation
- PBKDF2 key derivation with 100,000 iterations (configurable)
- Keys should be stored securely with appropriate permissions

### Key Management

```bash
# Generate a secure random key
dedup-fuse generate-key > key.bin
chmod 600 key.bin

# Derive key from password
dedup-fuse derive-key --password "YourPassword" > key.bin
chmod 600 key.bin
```

### Access Control

```bash
# Restrict access to storage directory
chmod 700 /path/to/storage

# Mount with specific user permissions
dedup-fuse --storage /path/to/storage \
           --mountpoint /path/to/mount \
           --uid $(id -u) --gid $(id -g)
```

## Monitoring and Debugging

### Enable Debug Logging

```bash
# Set log level
export RUST_LOG=debug

# Run with debug output
dedup-fuse --debug \
    --storage /tmp/storage \
    --mountpoint /tmp/mount \
    --key-file key.bin
```

### Logging Levels

- `error`: Critical errors only
- `warn`: Warnings and errors
- `info`: Informational messages (default)
- `debug`: Detailed debug information
- `trace`: Very verbose tracing

### Common Issues

#### Permission Denied

```bash
# Ensure FUSE module is loaded
lsmod | grep fuse

# Add user to fuse group
sudo usermod -a -G fuse $USER

# Ensure proper permissions
ls -la /dev/fuse
```

#### Mount Failed

```bash
# Check if mountpoint is in use
fusermount3 -u /path/to/mount

# Verify FUSE is available
which fusermount3

# Check for conflicting mounts
mount | grep fuse
```

#### Performance Issues

- Increase cache size: `--cache-size 1024`
- Reduce compression level: `--compression-level 1`
- Use larger chunk sizes: `--chunk-size 32`
- Ensure storage backend is on fast disk (SSD recommended)

## Development

### Project Structure

```
.
├── src/
│   ├── cache/           # LRU caching implementation
│   ├── compression/     # Zstandard compression
│   ├── crypto/          # AES-256-GCM encryption
│   ├── filesystem/      # FUSE operations
│   ├── index/           # B-Tree and hash indexing
│   ├── snapshot/        # CoW snapshots
│   ├── storage/         # Storage backend
│   ├── config.rs        # Configuration management
│   ├── error.rs         # Error types
│   ├── utils.rs         # Utility functions
│   ├── lib.rs           # Library root
│   └── main.rs          # Binary entry point
├── tests/
│   ├── integration/     # Integration tests
│   └── unit/            # Additional unit tests
├── benches/             # Performance benchmarks
├── examples/            # Usage examples
└── docs/                # Additional documentation
```

### Building Documentation

```bash
# Generate API documentation
cargo doc --no-deps --open

# Generate with private items
cargo doc --no-deps --document-private-items --open
```

### Code Quality

```bash
# Run clippy lints
cargo clippy -- -D warnings

# Format code
cargo fmt --check

# Security audit
cargo audit
```

## API Documentation

### Library Usage

Add to `Cargo.toml`:

```toml
[dependencies]
dedup-fuse = "0.1.0"
```

Example code:

```rust
use dedup_fuse::{Config, DedupFilesystem};
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    // Configure filesystem
    let mut config = Config::default();
    config.storage.path = PathBuf::from("./storage");
    config.crypto.key = vec![0u8; 32]; // Use proper key in production
    config.validate()?;

    // Create filesystem instance
    let fs = DedupFilesystem::new(config)?;
    
    // Mount filesystem
    // fs.mount("/mnt/dedup")?;
    
    Ok(())
}
```

## Contributing

### Guidelines

1. Follow Rust standard coding conventions
2. Add tests for new features
3. Update documentation
4. Run `cargo fmt` and `cargo clippy`
5. Ensure all tests pass

### Submitting Changes

1. Fork the repository
2. Create a feature branch
3. Make your changes with clear commit messages
4. Add tests and documentation
5. Submit a pull request

## License

MIT License - See LICENSE file for details

## Support

For issues, questions, or contributions:

- **Email**: Timo.werninghaus@werit-solutions.com
- **GitHub**: https://github.com/Timo4467/FUSE-Filesystem

## Acknowledgments

- FUSE library and community
- Zstandard compression algorithm
- BLAKE3 hashing algorithm
- Rust cryptography ecosystem

## Version History

### Version 0.1.0 (Current)

- Initial release
- Content-based deduplication
- Zstandard compression
- AES-256-GCM encryption
- Multiple chunking strategies
- Copy-on-Write snapshots
- LRU caching
- Comprehensive test suite

## Future Roadmap

- Distributed storage support
- Advanced snapshot management
- Filesystem repair tools
- Web-based management interface
- Cloud storage backends
- Incremental backups
- Extended attribute support
- Access control lists (ACLs)
