# Testing Guide

## Author

**Timo Werninghaus**  
Email: Timo.werninghaus@werit-solutions.com

## Overview

This document provides comprehensive testing procedures for the deduplicating FUSE filesystem, including unit tests, integration tests, performance benchmarks, and manual testing procedures.

## Test Suite Organization

### Directory Structure

```
tests/
├── integration/              # Integration tests
│   ├── mod.rs
│   ├── filesystem_tests.rs
│   ├── dedup_tests.rs
│   ├── encryption_tests.rs
│   ├── snapshot_tests.rs
│   └── concurrent_tests.rs
├── unit/                     # Additional unit tests
│   ├── mod.rs
│   ├── btree_tests.rs
│   ├── chunk_tests.rs
│   └── compression_tests.rs
├── integration_tests.rs      # Integration test runner
└── unit_tests.rs             # Unit test runner

benches/                      # Performance benchmarks
├── compression_bench.rs
├── crypto_bench.rs
├── dedup_bench.rs
└── filesystem_bench.rs

src/                          # Inline unit tests
└── **/*.rs                   # Tests in module files
```

## Running Tests

### Prerequisites

```bash
# Ensure all dependencies are installed
cargo build

# Install FUSE for integration tests
sudo apt-get install fuse3 libfuse3-dev  # Ubuntu/Debian
sudo dnf install fuse3 fuse3-devel       # Fedora/RHEL
```

### Quick Test Commands

```bash
# Run all tests
cargo test

# Run with detailed output
cargo test -- --nocapture

# Run with specific log level
RUST_LOG=debug cargo test

# Run tests in parallel (default)
cargo test

# Run tests serially
cargo test -- --test-threads=1

# Run specific test
cargo test test_name

# Run tests matching pattern
cargo test dedup

# Show test execution time
cargo test -- --show-output
```

## Unit Tests

Unit tests are located inline with the source code in each module.

### Running Unit Tests

```bash
# Run all unit tests
cargo test --lib

# Run specific module tests
cargo test --lib cache
cargo test --lib compression
cargo test --lib crypto
cargo test --lib storage
cargo test --lib filesystem
```

### Unit Test Coverage

#### Cache Module

```bash
cargo test --lib cache::

# Tests:
# - LRU eviction policy
# - Concurrent access
# - Cache statistics
# - Clear operations
# - Size and count limits
```

**Test Cases**:
- `test_basic_operations`: Insert, get, remove
- `test_lru_order`: LRU eviction verification
- `test_concurrent_access`: Thread-safety
- `test_eviction_by_count`: Entry limit enforcement
- `test_stats`: Statistics tracking

#### Compression Module

```bash
cargo test --lib compression::

# Tests:
# - Compression/decompression roundtrip
# - Multiple compression levels
# - Adaptive compression
# - Header parsing
# - Edge cases (empty data, incompressible)
```

**Test Cases**:
- `test_compress_decompress`: Basic roundtrip
- `test_compression_levels`: Level 1-22
- `test_incompressible_data`: Adaptive mode
- `test_compression_header`: Header integrity
- `test_streaming`: Large file handling

#### Crypto Module

```bash
cargo test --lib crypto::

# Tests:
# - Encryption/decryption roundtrip
# - Key generation
# - Key derivation (PBKDF2)
# - Nonce uniqueness
# - Authentication
```

**Test Cases**:
- `test_encrypt_decrypt`: Basic roundtrip
- `test_generate_key`: Random key generation
- `test_derive_key`: Password-based derivation
- `test_unique_nonces`: Nonce generation
- `test_corrupted_ciphertext`: Authentication failure
- `test_wrong_nonce`: Decryption failure

#### Storage Module

```bash
cargo test --lib storage::

# Tests:
# - Chunk operations
# - Deduplication
# - Content-addressable storage
# - Metadata management
# - Sharding
```

**Test Cases**:
- `test_fixed_chunking`: Fixed-size chunking
- `test_content_defined_chunking`: CDC algorithm
- `test_fastcdc_chunking`: FastCDC algorithm
- `test_deduplication`: Duplicate detection
- `test_sharding`: Shard distribution

## Integration Tests

Integration tests verify component interactions and end-to-end workflows.

### Running Integration Tests

```bash
# Run all integration tests
cargo test --test integration_tests

# Run specific integration test file
cargo test --test integration_tests filesystem_tests
cargo test --test integration_tests dedup_tests
cargo test --test integration_tests encryption_tests
cargo test --test integration_tests snapshot_tests
cargo test --test integration_tests concurrent_tests

# Run with verbose output
cargo test --test integration_tests -- --nocapture
```

### Integration Test Suites

#### Filesystem Tests

```bash
cargo test --test integration_tests filesystem

# Tests:
# - File creation and deletion
# - Directory operations
# - Read/write operations
# - Attribute management
# - Garbage collection
```

**Test Scenarios**:
```rust
// Test file creation
#[test]
fn test_create_file() {
    // Create filesystem
    // Create file
    // Verify file exists
    // Check attributes
}

// Test directory operations
#[test]
fn test_directory_operations() {
    // Create directory
    // List contents
    // Remove directory
}

// Test garbage collection
#[test]
fn test_garbage_collection() {
    // Store data
    // Delete data
    // Run GC
    // Verify cleanup
}
```

#### Deduplication Tests

```bash
cargo test --test integration_tests dedup

# Tests:
# - Identical chunk detection
# - Partial deduplication
# - Reference counting
# - Statistics tracking
```

**Test Scenarios**:
```rust
// Test full deduplication
#[test]
fn test_full_deduplication() {
    // Store identical files
    // Verify only one copy stored
    // Check dedup statistics
}

// Test partial deduplication
#[test]
fn test_partial_deduplication() {
    // Store files with common chunks
    // Verify shared chunks
    // Check dedup ratio
}
```

#### Encryption Tests

```bash
cargo test --test integration_tests encryption

# Tests:
# - End-to-end encryption
# - Key management
# - Password-based encryption
# - Rekey operations
```

**Test Scenarios**:
```rust
// Test encryption workflow
#[test]
fn test_encryption_roundtrip() {
    // Store encrypted data
    // Retrieve and decrypt
    // Verify data integrity
}

// Test rekey operation
#[test]
fn test_rekey() {
    // Store data with key1
    // Change to key2
    // Verify data accessible
}
```

#### Snapshot Tests

```bash
cargo test --test integration_tests snapshot

# Tests:
# - Snapshot creation
# - Snapshot listing
# - Snapshot deletion
# - CoW behavior
```

**Test Scenarios**:
```rust
// Test snapshot creation
#[test]
fn test_create_snapshot() {
    // Store data
    // Create snapshot
    // Modify data
    // Verify snapshot unchanged
}

// Test snapshot deletion
#[test]
fn test_delete_snapshot() {
    // Create snapshot
    // Delete snapshot
    // Verify cleanup
}
```

#### Concurrent Tests

```bash
cargo test --test integration_tests concurrent

# Tests:
# - Concurrent reads
# - Concurrent writes
# - Cache consistency
# - Thread safety
```

**Test Scenarios**:
```rust
// Test concurrent writes
#[test]
fn test_concurrent_writes() {
    // Spawn multiple threads
    // Write different files
    // Verify all writes succeed
    // Check data integrity
}

// Test concurrent deduplication
#[test]
fn test_concurrent_deduplication() {
    // Multiple threads store same data
    // Verify correct reference counting
    // Check for race conditions
}
```

## Performance Benchmarks

Benchmarks measure performance characteristics of critical operations.

### Running Benchmarks

```bash
# Run all benchmarks
cargo bench

# Run specific benchmark suite
cargo bench --bench compression_bench
cargo bench --bench crypto_bench
cargo bench --bench dedup_bench
cargo bench --bench filesystem_bench

# Run with specific configuration
cargo bench -- --sample-size 100

# Save baseline
cargo bench -- --save-baseline main

# Compare against baseline
cargo bench -- --baseline main

# Generate detailed report
cargo bench -- --verbose
```

### Benchmark Suites

#### Compression Benchmarks

```bash
cargo bench --bench compression_bench

# Benchmarks:
# - Compression at different levels (1, 3, 5, 10, 15, 22)
# - Decompression performance
# - Different data sizes
# - Different data compressibility
```

**Metrics Measured**:
- Throughput (GB/s or MB/s)
- Latency (microseconds)
- Compression ratio
- CPU usage

**Example Results**:
```
compression_levels/1    time:   [15.3 µs 16.1 µs 17.0 µs]
                        thrpt:  [3.59 GiB/s 3.79 GiB/s 3.98 GiB/s]
compression_levels/3    time:   [23.5 µs 24.0 µs 24.6 µs]
                        thrpt:  [2.48 GiB/s 2.55 GiB/s 2.60 GiB/s]
```

#### Crypto Benchmarks

```bash
cargo bench --bench crypto_bench

# Benchmarks:
# - Encryption performance
# - Decryption performance
# - Key derivation (PBKDF2)
# - Different data sizes
```

**Metrics Measured**:
- Encryption throughput
- Decryption throughput
- Key derivation time
- Memory usage

#### Deduplication Benchmarks

```bash
cargo bench --bench dedup_bench

# Benchmarks:
# - Hash computation (BLAKE3)
# - Chunking algorithms
# - Duplicate detection
# - Reference counting
```

**Metrics Measured**:
- Hashing throughput
- Chunking throughput
- Dedup detection latency

#### Filesystem Benchmarks

```bash
cargo bench --bench filesystem_bench

# Benchmarks:
# - File creation
# - File read/write
# - Directory operations
# - Metadata operations
```

**Metrics Measured**:
- Operations per second
- Latency distribution
- Throughput (MB/s)

## Manual Testing

### Basic Functionality Test

```bash
#!/bin/bash
# basic_test.sh

# Setup
STORAGE="/tmp/test-storage"
MOUNT="/tmp/test-mount"
KEY="$HOME/.config/dedup-fuse/test-key.bin"

mkdir -p "$STORAGE" "$MOUNT"
dedup-fuse generate-key > "$KEY"

# Mount filesystem
dedup-fuse --storage "$STORAGE" \
           --mountpoint "$MOUNT" \
           --key-file "$KEY" &
FUSE_PID=$!

sleep 2

# Test operations
echo "Test 1: Create file"
echo "Hello, World!" > "$MOUNT/test.txt"
cat "$MOUNT/test.txt"

echo "Test 2: Create directory"
mkdir "$MOUNT/testdir"
ls -la "$MOUNT/"

echo "Test 3: Copy file"
cp "$MOUNT/test.txt" "$MOUNT/testdir/copy.txt"
diff "$MOUNT/test.txt" "$MOUNT/testdir/copy.txt"

echo "Test 4: Delete file"
rm "$MOUNT/test.txt"
ls -la "$MOUNT/"

# Cleanup
fusermount3 -u "$MOUNT"
wait $FUSE_PID
rm -rf "$STORAGE" "$MOUNT" "$KEY"

echo "All tests passed!"
```

### Deduplication Test

```bash
#!/bin/bash
# dedup_test.sh

MOUNT="/tmp/test-mount"

# Create base file (1MB)
dd if=/dev/urandom of="$MOUNT/base.dat" bs=1M count=1

# Create 100 duplicates
for i in {1..100}; do
    cp "$MOUNT/base.dat" "$MOUNT/dup_$i.dat"
done

# Check storage usage
du -sh "$MOUNT"
du -sh /tmp/test-storage

# Expected: ~1MB physical storage
# ~101MB logical storage
# Dedup ratio: ~100x
```

### Encryption Test

```bash
#!/bin/bash
# encryption_test.sh

STORAGE="/tmp/test-storage"
MOUNT="/tmp/test-mount"

# Write test data
echo "Sensitive data" > "$MOUNT/secret.txt"

# Unmount
fusermount3 -u "$MOUNT"

# Verify data is encrypted on disk
cat "$STORAGE"/shard_*/chunks/*/* | strings
# Should not contain "Sensitive data"

# Remount and verify
dedup-fuse --storage "$STORAGE" \
           --mountpoint "$MOUNT" \
           --key-file "$KEY"

cat "$MOUNT/secret.txt"
# Should output: "Sensitive data"
```

### Performance Test

```bash
#!/bin/bash
# performance_test.sh

MOUNT="/tmp/test-mount"

# Sequential write test
echo "Testing sequential write..."
dd if=/dev/zero of="$MOUNT/write_test.dat" bs=1M count=1024 conv=fdatasync
# Note throughput

# Sequential read test
echo "Testing sequential read..."
dd if="$MOUNT/write_test.dat" of=/dev/null bs=1M
# Note throughput

# Random I/O test (requires fio)
echo "Testing random I/O..."
fio --name=randwrite --ioengine=libaio --rw=randwrite \
    --bs=4k --numjobs=4 --size=1G --runtime=60 \
    --directory="$MOUNT" --group_reporting

# Metadata operations
echo "Testing metadata operations..."
time (
    for i in {1..10000}; do
        touch "$MOUNT/file_$i"
    done
)
```

### Stress Test

```bash
#!/bin/bash
# stress_test.sh

MOUNT="/tmp/test-mount"

# Concurrent operations
for i in {1..10}; do
    (
        for j in {1..1000}; do
            echo "Process $i file $j" > "$MOUNT/p${i}_f${j}.txt"
            cat "$MOUNT/p${i}_f${j}.txt" > /dev/null
            rm "$MOUNT/p${i}_f${j}.txt"
        done
    ) &
done

wait
echo "Stress test completed"
```

## Continuous Integration

### GitHub Actions Workflow

```yaml
name: CI

on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v2
      
      - name: Install Rust
        uses: actions-rs/toolchain@v1
        with:
          toolchain: stable
          profile: minimal
          override: true
      
      - name: Install FUSE
        run: sudo apt-get install -y fuse3 libfuse3-dev
      
      - name: Run tests
        run: cargo test --all
      
      - name: Run clippy
        run: cargo clippy -- -D warnings
      
      - name: Check formatting
        run: cargo fmt --check

  bench:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v2
      
      - name: Install Rust
        uses: actions-rs/toolchain@v1
        with:
          toolchain: stable
          profile: minimal
          override: true
      
      - name: Run benchmarks
        run: cargo bench --no-run
```

## Test Coverage

### Measuring Coverage

```bash
# Install tarpaulin
cargo install cargo-tarpaulin

# Generate coverage report
cargo tarpaulin --out Html --output-dir coverage

# View report
xdg-open coverage/index.html
```

### Coverage Goals

- Unit test coverage: > 80%
- Integration test coverage: > 70%
- Critical paths: > 95%

## Debugging Tests

### Enable Verbose Logging

```bash
# Run tests with debug output
RUST_LOG=debug cargo test -- --nocapture

# Run specific test with trace logging
RUST_LOG=trace cargo test test_name -- --nocapture

# Log to file
RUST_LOG=debug cargo test 2>&1 | tee test.log
```

### Using GDB

```bash
# Build with debug symbols
cargo build --tests

# Run test under GDB
rust-gdb target/debug/deps/integration_tests-*

# Set breakpoint
(gdb) break filesystem_tests::test_create_file
(gdb) run
```

### Memory Debugging with Valgrind

```bash
# Build tests
cargo build --tests

# Run under valgrind
valgrind --leak-check=full target/debug/deps/integration_tests-*
```

## Test Data Generation

### Generate Test Files

```bash
#!/bin/bash
# generate_test_data.sh

# Generate random data
dd if=/dev/urandom of=random.dat bs=1M count=100

# Generate compressible data
yes "This is test data" | head -c 100M > compressible.dat

# Generate sparse file
dd if=/dev/zero of=sparse.dat bs=1M seek=100 count=0

# Generate binary file
seq 1 1000000 | gzip > binary.dat.gz
```

## Regression Testing

### Baseline Tests

```bash
# Save current performance baseline
cargo bench -- --save-baseline main

# After changes, compare
cargo bench -- --baseline main

# Review differences
```

### Test Matrix

| Test Type | Frequency | Duration | Coverage |
|-----------|-----------|----------|----------|
| Unit | Every commit | < 1 min | 80%+ |
| Integration | Every commit | < 5 min | 70%+ |
| Benchmark | Daily | < 30 min | N/A |
| Stress | Weekly | Hours | N/A |
| Soak | Monthly | Days | N/A |

## Troubleshooting

### Common Test Failures

**Permission Denied**:
```bash
# Add user to fuse group
sudo usermod -a -G fuse $USER

# Relogin required
```

**Mount Failed**:
```bash
# Unmount any existing mounts
fusermount3 -u /tmp/test-mount

# Check FUSE is loaded
lsmod | grep fuse
```

**Test Timeout**:
```bash
# Increase timeout
cargo test -- --test-threads=1 --timeout 600
```

**Flaky Tests**:
```bash
# Run multiple times
for i in {1..10}; do cargo test || break; done
```

## Best Practices

1. **Test Isolation**: Each test should be independent
2. **Cleanup**: Always cleanup test artifacts
3. **Determinism**: Tests should be reproducible
4. **Coverage**: Aim for high coverage of critical paths
5. **Performance**: Benchmark critical operations
6. **Documentation**: Document test scenarios
7. **Maintenance**: Keep tests up to date with code changes

## Reporting Issues

When reporting test failures, include:

1. Test name and location
2. Error message and stack trace
3. Environment details (OS, Rust version)
4. Steps to reproduce
5. Expected vs actual behavior
6. Relevant logs

## Contact

For testing questions or issues:

**Timo Werninghaus**  
Email: Timo.werninghaus@werit-solutions.com
