//!  Deduplication performance benchmarks. 

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId, Throughput};
use dedup_fuse::{Config, DedupFilesystem};
use dedup_fuse::config::ChunkingStrategy;
use tempfile::TempDir;

fn bench_config(strategy: ChunkingStrategy) -> (Config, TempDir) {
    let temp_dir = TempDir::new().unwrap();
    let mut config = Config::default();
    config.storage.path = temp_dir.path().to_path_buf();
    config.crypto.enabled = false;
    config.compression.enabled = false;
    config.dedup.chunking = strategy;
    (config, temp_dir)
}

fn bench_chunking_strategies(c: &mut Criterion) {
    let mut group = c. benchmark_group("chunking_strategies");

    let data = vec![0x42u8; 1048576]; // 1 MB

    for strategy in [
        ChunkingStrategy::Fixed,
        ChunkingStrategy::ContentDefined,
        ChunkingStrategy:: FastCDC,
    ]
    .iter()
    {
        group.throughput(Throughput::Bytes(data.len() as u64));
        
        group.bench_with_input(
            BenchmarkId::new("chunking", format!("{:?}", strategy)),
            strategy,
            |b, &strategy| {
                let (config, _temp) = bench_config(strategy);
                let fs = DedupFilesystem:: new(config).unwrap();

                b.iter(|| {
                    fs.storage().store(black_box(&data)).unwrap()
                });
            },
        );
    }

    group.finish();
}

fn bench_deduplication_ratio(c: &mut Criterion) {
    let mut group = c.benchmark_group("deduplication_ratio");

    for duplicate_count in [1, 2, 5, 10, 20].iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(duplicate_count),
            duplicate_count,
            |b, &duplicate_count| {
                let (config, _temp) = bench_config(ChunkingStrategy::Fixed);
                let fs = DedupFilesystem::new(config).unwrap();
                let data = vec![0x99u8; 65536];

                b.iter(|| {
                    for _ in 0..duplicate_count {
                        fs.storage().store(black_box(&data)).unwrap();
                    }
                });
            },
        );
    }

    group.finish();
}

fn bench_hash_computation(c: &mut Criterion) {
    let mut group = c.benchmark_group("hash_computation");

    for size in [1024, 4096, 16384, 65536]. iter() {
        group.throughput(Throughput::Bytes(*size as u64));
        
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let data = vec![0xABu8; size];

            b.iter(|| {
                dedup_fuse::utils::hash_data(black_box(&data))
            });
        });
    }

    group.finish();
}

fn bench_refcount_operations(c: &mut Criterion) {
    let mut group = c.benchmark_group("refcount_operations");

    group.bench_function("increment_refcount", |b| {
        let (config, _temp) = bench_config(ChunkingStrategy::Fixed);
        let fs = DedupFilesystem::new(config).unwrap();
        let data = vec![0x11u8; 4096];
        let chunks = fs.storage().store(&data).unwrap();

        b.iter(|| {
            for chunk in &chunks {
                // This would increment in a real scenario
                black_box(chunk);
            }
        });
    });

    group.finish();
}

fn bench_duplicate_detection(c: &mut Criterion) {
    let mut group = c.benchmark_group("duplicate_detection");

    for num_files in [10, 50, 100].iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(num_files),
            num_files,
            |b, &num_files| {
                let (config, _temp) = bench_config(ChunkingStrategy::Fixed);
                let fs = DedupFilesystem::new(config).unwrap();

                // Pre-populate with files
                for i in 0.. num_files {
                    let data = if i % 2 == 0 {
                        vec![0xAAu8; 4096] // Duplicate
                    } else {
                        vec![i as u8; 4096] // Unique
                    };
                    fs.storage().store(&data).unwrap();
                }

                let test_data = vec![0xAAu8; 4096]; // Will be duplicate

                b.iter(|| {
                    fs.storage().store(black_box(&test_data)).unwrap()
                });
            },
        );
    }

    group.finish();
}

fn bench_gc_performance(c: &mut Criterion) {
    let mut group = c.benchmark_group("gc_performance");
    group.sample_size(10);

    for num_chunks in [100, 500, 1000]. iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(num_chunks),
            num_chunks,
            |b, &num_chunks| {
                b.iter_with_setup(
                    || {
                        let (config, temp) = bench_config(ChunkingStrategy::Fixed);
                        let fs = DedupFilesystem::new(config).unwrap();

                        // Create and delete chunks
                        for i in 0..num_chunks {
                            let data = vec![i as u8; 1024];
                            let chunks = fs.storage().store(&data).unwrap();
                            if i % 2 == 0 {
                                fs.storage().delete(&chunks).unwrap();
                            }
                        }

                        (fs, temp)
                    },
                    |(fs, _temp)| {
                        fs.storage().gc().unwrap()
                    },
                );
            },
        );
    }

    group.finish();
}

fn bench_partial_dedup(c: &mut Criterion) {
    let mut group = c.benchmark_group("partial_dedup");

    group.bench_function("mixed_content", |b| {
        let (config, _temp) = bench_config(ChunkingStrategy:: FastCDC);
        let fs = DedupFilesystem:: new(config).unwrap();

        let common = vec![0x00u8; 32768];
        let unique = vec![0xFFu8; 32768];

        b.iter(|| {
            let mut data = Vec::new();
            data.extend_from_slice(black_box(&common));
            data.extend_from_slice(black_box(&unique));
            fs.storage().store(&data).unwrap()
        });
    });

    group.finish();
}

criterion_group!(
    benches,
    bench_chunking_strategies,
    bench_deduplication_ratio,
    bench_hash_computation,
    bench_refcount_operations,
    bench_duplicate_detection,
    bench_gc_performance,
    bench_partial_dedup,
);

criterion_main!(benches);