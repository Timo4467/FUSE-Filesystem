//! Filesystem performance benchmarks. 

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId, Throughput};
use dedup_fuse::{Config, DedupFilesystem};
use tempfile::TempDir;

fn bench_config() -> (Config, TempDir) {
    let temp_dir = TempDir::new().unwrap();
    let mut config = Config::default();
    config.storage. path = temp_dir.path().to_path_buf();
    config.crypto.enabled = false;
    config. compression.enabled = false;
    (config, temp_dir)
}

fn bench_store_file(c: &mut Criterion) {
    let mut group = c.benchmark_group("store_file");

    for size in [1024, 4096, 16384, 65536, 262144, 1048576]. iter() {
        group.throughput(Throughput::Bytes(*size as u64));
        
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let (config, _temp) = bench_config();
            let fs = DedupFilesystem::new(config).unwrap();
            let data = vec![0x42u8; size];

            b.iter(|| {
                fs.storage().store(black_box(&data)).unwrap()
            });
        });
    }

    group.finish();
}

fn bench_retrieve_file(c: &mut Criterion) {
    let mut group = c.benchmark_group("retrieve_file");

    for size in [1024, 4096, 16384, 65536, 262144, 1048576].iter() {
        group.throughput(Throughput::Bytes(*size as u64));
        
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let (config, _temp) = bench_config();
            let fs = DedupFilesystem::new(config).unwrap();
            let data = vec![0x55u8; size];
            let chunks = fs.storage().store(&data).unwrap();

            b.iter(|| {
                fs.storage().retrieve(black_box(&chunks)).unwrap()
            });
        });
    }

    group.finish();
}

fn bench_store_retrieve_cycle(c: &mut Criterion) {
    let mut group = c.benchmark_group("store_retrieve_cycle");

    for size in [4096, 65536, 1048576].iter() {
        group.throughput(Throughput::Bytes(*size as u64));
        
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let (config, _temp) = bench_config();
            let fs = DedupFilesystem::new(config).unwrap();
            let data = vec![0xAAu8; size];

            b.iter(|| {
                let chunks = fs.storage().store(black_box(&data)).unwrap();
                let retrieved = fs.storage().retrieve(&chunks).unwrap();
                black_box(retrieved)
            });
        });
    }

    group.finish();
}

fn bench_concurrent_writes(c: &mut Criterion) {
    let mut group = c.benchmark_group("concurrent_writes");
    group.sample_size(10);

    for num_threads in [2, 4, 8]. iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(num_threads),
            num_threads,
            |b, &num_threads| {
                let (config, _temp) = bench_config();
                let fs = std::sync::Arc::new(DedupFilesystem::new(config).unwrap());

                b.iter(|| {
                    let mut handles = vec![];
                    
                    for i in 0.. num_threads {
                        let fs_clone = std::sync::Arc::clone(&fs);
                        let handle = std::thread::spawn(move || {
                            let data = vec![i as u8; 4096];
                            fs_clone.storage().store(&data).unwrap()
                        });
                        handles.push(handle);
                    }

                    for handle in handles {
                        handle.join().unwrap();
                    }
                });
            },
        );
    }

    group.finish();
}

fn bench_metadata_operations(c: &mut Criterion) {
    let mut group = c.benchmark_group("metadata_operations");

    group.bench_function("alloc_inode", |b| {
        let (config, _temp) = bench_config();
        let fs = DedupFilesystem::new(config).unwrap();
        let metadata = fs.storage().metadata();

        b.iter(|| {
            black_box(metadata. alloc_ino())
        });
    });

    group.bench_function("get_inode", |b| {
        let (config, _temp) = bench_config();
        let fs = DedupFilesystem:: new(config).unwrap();

        b.iter(|| {
            fs.storage().metadata().get(black_box(1))
        });
    });

    group.finish();
}

fn bench_cache_performance(c: &mut Criterion) {
    let mut group = c.benchmark_group("cache_performance");

    group.bench_function("cache_hit", |b| {
        let (config, _temp) = bench_config();
        let fs = DedupFilesystem::new(config).unwrap();
        let data = vec![0x77u8; 4096];
        let chunks = fs.storage().store(&data).unwrap();

        // Warm up cache
        fs.storage().retrieve(&chunks).unwrap();

        b.iter(|| {
            fs.storage().retrieve(black_box(&chunks)).unwrap()
        });
    });

    group.bench_function("cache_miss", |b| {
        let (config, _temp) = bench_config();
        let fs = DedupFilesystem::new(config).unwrap();

        b.iter(|| {
            let data = vec![rand::random::<u8>(); 4096];
            let chunks = fs.storage().store(&data).unwrap();
            fs.storage().retrieve(&chunks).unwrap()
        });
    });

    group.finish();
}

criterion_group!(
    benches,
    bench_store_file,
    bench_retrieve_file,
    bench_store_retrieve_cycle,
    bench_concurrent_writes,
    bench_metadata_operations,
    bench_cache_performance,
);

criterion_main!(benches);