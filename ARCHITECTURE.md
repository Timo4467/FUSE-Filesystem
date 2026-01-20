# Architecture Documentation

## Author

**Timo Werninghaus**  
Email: Timo.werninghaus@werit-solutions.com

## System Architecture

This document provides a comprehensive overview of the deduplicating FUSE filesystem architecture, including component interactions, data flow, and design decisions.

## High-Level Architecture

The system is organized in a layered architecture, where each layer has specific responsibilities and well-defined interfaces.

```
┌─────────────────────────────────────────────────────┐
│              FUSE Kernel Interface                   │
└─────────────────────────────────────────────────────┘
                        ↕
┌─────────────────────────────────────────────────────┐
│              FUSE Operations Layer                   │
│  (Filesystem, Inode Management, File Operations)    │
└─────────────────────────────────────────────────────┘
                        ↕
┌─────────────────────────────────────────────────────┐
│              Snapshot Layer (CoW)                    │
└─────────────────────────────────────────────────────┘
                        ↕
┌─────────────────────────────────────────────────────┐
│              Cache Layer (LRU)                       │
└─────────────────────────────────────────────────────┘
                        ↕
┌─────────────────────────────────────────────────────┐
│         Storage Manager (Orchestration)              │
└─────────────────────────────────────────────────────┘
                        ↕
        ┌───────────────┴───────────────┐
        ↓                               ↓
┌───────────────┐              ┌────────────────┐
│ Deduplication │              │  Metadata      │
│    Engine     │              │    Store       │
└───────────────┘              └────────────────┘
        ↓                               ↓
┌───────────────────────────────────────────────┐
│          Chunking Algorithms                   │
│  (Fixed, Content-Defined, FastCDC)            │
└───────────────────────────────────────────────┘
        ↓                               ↓
┌───────────────┐              ┌────────────────┐
│  Compression  │              │   Encryption   │
│   (Zstandard) │              │  (AES-256-GCM) │
└───────────────┘              └────────────────┘
        ↓                               ↓
┌─────────────────────────────────────────────────┐
│      Storage Backend (Content-Addressable)      │
│           (Sharded for Parallelism)             │
└─────────────────────────────────────────────────┘
        ↓
┌─────────────────────────────────────────────────┐
│         Index Layer (B-Tree / Hash Index)       │
└─────────────────────────────────────────────────┘
```

## Component Details

### 1. FUSE Operations Layer

**Location**: `src/filesystem/`

**Responsibilities**:
- Implement FUSE protocol operations
- Manage inodes and file handles
- Handle file and directory operations
- Maintain filesystem metadata

**Key Components**:

- `FuseFilesystem`: Main FUSE implementation
- `InodeTable`: Inode management and allocation
- `FileHandle`: File handle tracking

**Operations Supported**:
- `lookup`: Resolve path to inode
- `getattr`: Get file/directory attributes
- `read`: Read file data
- `write`: Write file data
- `readdir`: List directory contents
- `create`: Create new files
- `unlink`: Delete files
- `mkdir`: Create directories
- `rmdir`: Remove directories

### 2. Snapshot Layer

**Location**: `src/snapshot/`

**Responsibilities**:
- Manage point-in-time snapshots
- Implement Copy-on-Write semantics
- Track block modifications
- Handle snapshot creation and deletion

**Key Components**:

- `SnapshotManager`: Snapshot lifecycle management
- `CowManager`: Copy-on-Write tracking
- `Snapshot`: Snapshot metadata

**Data Structures**:
```rust
pub struct Snapshot {
    pub id: u64,
    pub name: String,
    pub created_at: u64,
    pub parent: Option<u64>,
}
```

### 3. Cache Layer

**Location**: `src/cache/`

**Responsibilities**:
- Cache frequently accessed data
- Implement LRU eviction policy
- Provide separate caches for metadata and data blocks
- Track cache statistics

**Key Components**:

- `Cache`: Multi-level cache manager
- `LruCache`: Generic LRU cache implementation

**Cache Types**:
- Metadata cache: Inode attributes, directory entries
- Block cache: Data chunks

**Eviction Policy**:
- Least Recently Used (LRU)
- Configurable size and entry count limits
- Thread-safe concurrent access

### 4. Storage Manager

**Location**: `src/storage/mod.rs`

**Responsibilities**:
- Orchestrate storage operations
- Coordinate deduplication, compression, and encryption
- Manage data flow between components
- Track storage statistics

**Key Components**:

- `StorageManager`: Central storage coordinator
- Integration with all storage subsystems

**Data Flow**:
```
Write: Data → Chunking → Dedup → Compression → Encryption → Storage
Read:  Storage → Decryption → Decompression → Reassembly → Data
```

### 5. Deduplication Engine

**Location**: `src/storage/dedup.rs`

**Responsibilities**:
- Track chunk reference counts
- Detect duplicate chunks
- Calculate deduplication statistics
- Manage chunk lifecycle

**Key Components**:

- `DedupEngine`: Deduplication logic
- `DedupStats`: Statistics tracking

**Algorithm**:
1. Compute BLAKE3 hash of chunk
2. Check if hash exists in index
3. If exists: increment reference count
4. If new: store chunk and create index entry

**Data Structures**:
```rust
struct RefCountEntry {
    refcount: u64,
    physical_size: u64,
}
```

### 6. Chunking Algorithms

**Location**: `src/storage/chunk.rs`

**Responsibilities**:
- Split data into chunks
- Support multiple chunking strategies
- Optimize for deduplication effectiveness

**Supported Strategies**:

#### Fixed-Size Chunking
- Constant chunk size
- Simplest implementation
- Lower deduplication efficiency
- Predictable performance

#### Content-Defined Chunking (CDC)
- Variable-size chunks based on content
- Better deduplication for shifted data
- Uses rolling hash (Rabin fingerprinting)
- Boundary detection based on hash patterns

#### FastCDC (Fast Content-Defined Chunking)
- Optimized CDC variant
- Gear hash table for faster rolling hash
- Configurable min/avg/max chunk sizes
- Best balance of speed and deduplication

**Chunk Structure**:
```rust
pub struct Chunk {
    pub data: Vec<u8>,
    pub hash: [u8; 32],
    pub offset: u64,
    pub size: usize,
}
```

### 7. Compression Layer

**Location**: `src/compression/`

**Responsibilities**:
- Compress data transparently
- Decompress on read
- Support adaptive compression
- Handle compression headers

**Key Components**:

- `CompressionManager`: Compression orchestration
- `ZstdCompressor`: Zstandard implementation

**Compression Header**:
```rust
struct CompressionHeader {
    magic: [u8; 4],        // "CMPR"
    version: u8,
    algorithm: u8,         // 0=none, 1=zstd
    level: i32,
    original_size: u64,
    compressed_size: u64,
}
```

**Adaptive Compression**:
- Skip compression if ratio < 95%
- Avoid compression overhead for incompressible data
- Configurable minimum size threshold

### 8. Encryption Layer

**Location**: `src/crypto/`

**Responsibilities**:
- Encrypt data at rest
- Decrypt on read
- Generate encryption keys
- Derive keys from passwords

**Key Components**:

- `EncryptionManager`: Encryption orchestration
- `AesGcmEncryptor`: AES-256-GCM implementation
- `KeyDerivation`: PBKDF2 key derivation

**Encryption Header**:
```rust
struct EncryptionHeader {
    magic: [u8; 4],        // "ENCR"
    version: u8,
    algorithm: u8,
    nonce: [u8; 12],
    original_size: u64,
    encrypted_size: u64,
}
```

**Key Derivation**:
- PBKDF2-HMAC-SHA256
- 100,000 iterations (default)
- 32-byte salt
- 256-bit keys

### 9. Storage Backend

**Location**: `src/storage/backend.rs`

**Responsibilities**:
- Store and retrieve chunks by hash
- Implement content-addressable storage
- Support sharding for parallelism
- Manage physical storage layout

**Key Components**:

- `StorageBackend`: Main storage interface
- `StorageShard`: Individual shard implementation

**Storage Layout**:
```
storage/
├── shard_000/
│   ├── metadata.bin
│   └── chunks/
│       ├── ab/
│       │   └── cd/
│       │       └── abcdef1234567890...
├── shard_001/
│   └── ...
└── shard_015/
    └── ...
```

**Sharding**:
- Configurable number of shards (default: 16)
- Parallel I/O operations
- Hash-based shard selection
- Load balancing across shards

### 10. Index Layer

**Location**: `src/index/`

**Responsibilities**:
- Fast hash lookups
- Maintain chunk-to-location mappings
- Support range queries
- Provide persistent indexing

**Key Components**:

- `Index` trait: Generic index interface
- `BTree`: B-Tree implementation
- `HashIndex`: Hash-based index

**Index Types**:

#### B-Tree Index
- Ordered key-value storage
- Range query support
- Efficient for sequential access
- Persistent on-disk storage

#### Hash Index
- O(1) average lookup time
- In-memory with persistence
- Best for random access
- Lower memory overhead

## Data Structures

### Inode Metadata

```rust
pub struct InodeMetadata {
    pub ino: u64,
    pub size: u64,
    pub nlink: u64,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub atime: u64,
    pub mtime: u64,
    pub ctime: u64,
    pub crtime: u64,
    pub chunks: Vec<[u8; 32]>,
    pub children: Vec<u64>,
}
```

### File Metadata

```rust
pub struct FileMetadata {
    pub ino: u64,
    pub name: String,
    pub size: u64,
    pub created_at: u64,
    pub modified_at: u64,
    pub chunks: Vec<[u8; 32]>,
}
```

### Deduplication Statistics

```rust
pub struct DedupStats {
    pub total_chunks: u64,
    pub unique_chunks: u64,
    pub logical_size: u64,
    pub physical_size: u64,
    pub dedup_ratio: f64,
    pub space_saved: u64,
}
```

## Concurrency Model

### Thread Safety

All major components are designed for concurrent access:

- **DashMap**: Lock-free concurrent hash maps
- **RwLock**: Reader-writer locks for shared state
- **Arc**: Atomic reference counting for shared ownership
- **Atomic operations**: Lock-free counters and flags

### Locking Strategy

- Fine-grained locks minimize contention
- Reader-writer locks allow concurrent reads
- Lock-free data structures where possible
- Avoid lock inversion through consistent lock ordering

### Synchronization Points

1. **Inode Table**: Per-inode locking
2. **Cache**: Lock-free with atomic operations
3. **Dedup Engine**: Per-hash locking
4. **Storage Backend**: Per-shard locking

## Performance Optimization

### Caching Strategy

1. **Metadata Cache**: Hot inodes and attributes
2. **Block Cache**: Frequently accessed data
3. **Hash Index Cache**: Recent hash lookups
4. **Write-through**: Consistency guarantees
5. **Read-ahead**: Prefetch sequential data

### I/O Optimization

1. **Async I/O**: Non-blocking operations
2. **Batching**: Group small operations
3. **Sharding**: Parallel storage access
4. **Compression**: Reduce I/O volume
5. **Deduplication**: Eliminate redundant writes

### Memory Management

1. **Zero-copy**: Avoid unnecessary allocations
2. **Buffer pooling**: Reuse memory buffers
3. **Streaming**: Process large files incrementally
4. **Lazy loading**: Load data on demand

## Security Architecture

### Threat Model

Protected Against:
- Unauthorized data access
- Data tampering
- Passive eavesdropping
- Dictionary attacks on passwords

### Security Layers

1. **Encryption at Rest**: All data encrypted on disk
2. **Authenticated Encryption**: AES-GCM prevents tampering
3. **Key Derivation**: PBKDF2 protects against brute force
4. **Secure Random**: Cryptographically secure nonces
5. **Hash Integrity**: BLAKE3 detects corruption

### Key Management

- Keys never stored in plaintext
- Separate key storage from data storage
- Support for hardware security modules (future)
- Key rotation capability (future)

## Error Handling

### Error Types

```rust
pub enum DedupError {
    Io(std::io::Error),
    Crypto(String),
    Compression(String),
    Dedup(String),
    InvalidPath(String),
    NotFound(String),
    PermissionDenied,
    Corruption(String),
}
```

### Error Recovery

1. **Transactional Operations**: Atomic commits
2. **Checksums**: Detect corruption
3. **Redundancy**: Store critical metadata multiple times
4. **Graceful Degradation**: Continue with reduced functionality
5. **Detailed Logging**: Aid in debugging and recovery

## Testing Strategy

### Unit Tests

- Individual component testing
- Mock dependencies
- Edge case coverage
- Property-based testing

### Integration Tests

- End-to-end workflows
- Component interaction
- Concurrent access patterns
- Error scenarios

### Performance Tests

- Benchmark suite
- Throughput measurement
- Latency profiling
- Resource utilization

### Stress Tests

- High concurrency
- Large file handling
- Extended runtime
- Resource exhaustion scenarios

## Monitoring and Observability

### Metrics

- Operations per second
- Latency percentiles (p50, p95, p99)
- Cache hit rates
- Deduplication ratios
- Compression ratios
- Space utilization

### Logging

- Structured logging with context
- Configurable log levels
- Performance tracing
- Error tracking

## Future Enhancements

### Planned Features

1. **Distributed Storage**: Multi-node support
2. **Replication**: Data redundancy
3. **Incremental Backups**: Efficient backup strategy
4. **Quota Management**: Per-user limits
5. **Extended Attributes**: Full xattr support
6. **ACLs**: Advanced access control
7. **Cloud Backends**: S3, Azure Blob, etc.
8. **Dedup Across Snapshots**: Global deduplication

### Performance Improvements

1. **GPU Acceleration**: Hash computation
2. **SIMD Optimization**: Vectorized operations
3. **io_uring**: Modern Linux I/O
4. **SPDK**: Userspace storage drivers
5. **DPDK**: High-performance networking

## References

- FUSE Documentation: https://libfuse.github.io/
- Zstandard: https://facebook.github.io/zstd/
- BLAKE3: https://github.com/BLAKE3-team/BLAKE3
- FastCDC Paper: "FastCDC: a Fast and Efficient Content-Defined Chunking Approach"
- AES-GCM: NIST Special Publication 800-38D
