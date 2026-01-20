//! Compression performance benchmarks.

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId, Throughput};
use dedup_fuse:: compression::{CompressionManager, ZstdCompressor, Compressor};
use dedup_fuse::config::CompressionConfig;

fn bench_compression_levels(c: &mut Criterion) {
    let mut group = c.benchmark_group("compression_levels");

    let data = vec![0x42u8; 65536];

    for level in [1, 3, 5, 10, 15, 22]. iter() {
        group.throughput(Throughput::Bytes(data.len() as u64));
        
        group.bench_with_input(BenchmarkId::from_parameter(level), level, |b, &level| {
            let compressor = ZstdCompressor::new(level).unwrap();

            b.iter(|| {
                compressor.compress(black_box(&data)).unwrap()
            });
        });
    }

    group.finish();
}

fn bench_decompression_levels(c: &mut Criterion) {
    let mut group = c.benchmark_group("decompression_levels");

    let data = vec![0x55u8; 65536];

    for level in [1, 3, 10, 22].iter() {
        group.throughput(Throughput:: Bytes(data.len() as u64));
        
        group. bench_with_input(BenchmarkId::from_parameter(level), level, |b, &level| {
            let compressor = ZstdCompressor:: new(level).unwrap();
            let compressed = compressor.compress(&data).unwrap();

            b.iter(|| {
                compressor
                    .decompress(black_box(&compressed), black_box(data.len()))
                    .unwrap()
            });
        });
    }

    group.finish();
}

fn bench_compression_data_sizes(c: &mut Criterion) {
    let mut group = c.benchmark_group("compression_data_sizes");

    let compressor = ZstdCompressor:: new(3).unwrap();

    for size in [1024, 4096, 16384, 65536, 262144, 1048576].iter() {
        group.throughput(Throughput:: Bytes(*size as u64));
        
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let data = vec![0xAAu8; size];

            b.iter(|| {
                compressor.compress(black_box(&data)).unwrap()
            });
        });
    }

    group.finish();
}

fn bench_compressibility(c: &mut Criterion) {
    let mut group = c.benchmark_group("compressibility");

    let compressor = ZstdCompressor:: new(3).unwrap();
    let size = 65536;

    group.throughput(Throughput::Bytes(size as u64));

    group.bench_function("highly_compressible", |b| {
        let data = vec![0x00u8; size]; // All zeros

        b.iter(|| {
            compressor.compress(black_box(&data)).unwrap()
        });
    });

    group.bench_function("moderately_compressible", |b| {
        let data = b"Hello World!  ". repeat(size / 13);

        b.iter(|| {
            compressor.compress(black_box(&data)).unwrap()
        });
    });

    group.bench_function("incompressible", |b| {
        let data:  Vec<u8> = (0..size).map(|i| (i * 7 + 13) as u8).collect();

        b.iter(|| {
            compressor.compress(black_box(&data)).unwrap()
        });
    });

    group.finish();
}

fn bench_compress_decompress_cycle(c:  &mut Criterion) {
    let mut group = c.benchmark_group("compress_decompress_cycle");

    for level in [1, 3, 10].iter() {
        for size in [4096, 65536, 1048576].iter() {
            group.throughput(Throughput::Bytes(*size as u64 * 2));
            
            let id = format!("level{}_size{}", level, size);
            group.bench_with_input(BenchmarkId::new("cycle", id), &(level, size), |b, &(&level, &size)| {
                let compressor = ZstdCompressor:: new(level).unwrap();
                let data = vec![0x42u8; size];

                b.iter(|| {
                    let compressed = compressor.compress(black_box(&data)).unwrap();
                    let decompressed = compressor
                        .decompress(&compressed, data.len())
                        .unwrap();
                    black_box(decompressed)
                });
            });
        }
    }

    group.finish();
}

fn bench_adaptive_compression(c: &mut Criterion) {
    let mut group = c.benchmark_group("adaptive_compression");

    group.bench_function("with_adaptive", |b| {
        let config = CompressionConfig {
            enabled: true,
            level: 3,
            min_size: 128,
            adaptive:  true,
        };
        let manager = CompressionManager::new(config).unwrap();
        let data = vec![0x99u8; 10000];

        b.iter(|| {
            manager.compress(black_box(&data)).unwrap()
        });
    });

    group.bench_function("without_adaptive", |b| {
        let config = CompressionConfig {
            enabled: true,
            level: 3,
            min_size: 128,
            adaptive: false,
        };
        let manager = CompressionManager::new(config).unwrap();
        let data = vec![0x99u8; 10000];

        b.iter(|| {
            manager.compress(black_box(&data)).unwrap()
        });
    });

    group.finish();
}

fn bench_compression_ratio_calculation(c: &mut Criterion) {
    let mut group = c.benchmark_group("compression_ratio");

    let config = CompressionConfig {
        enabled: true,
        level:  3,
        min_size: 0,
        adaptive: false,
    };
    let manager = CompressionManager::new(config).unwrap();
    let data = vec![0xFFu8; 100000];
    let compressed = manager.compress(&data).unwrap();

    group.bench_function("calculate_ratio", |b| {
        b.iter(|| {
            manager.compression_ratio(black_box(&compressed))
        });
    });

    group.finish();
}

fn bench_concurrent_compression(c: &mut Criterion) {
    let mut group = c.benchmark_group("concurrent_compression");
    group.sample_size(10);

    for num_threads in [2, 4, 8].iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(num_threads),
            num_threads,
            |b, &num_threads| {
                let compressor = std::sync::Arc::new(ZstdCompressor::new(3).unwrap());

                b. iter(|| {
                    let mut handles = vec![];

                    for i in 0..num_threads {
                        let compressor_clone = std::sync::Arc::clone(&compressor);
                        let handle = std::thread::spawn(move || {
                            let data = vec![i as u8; 4096];
                            compressor_clone.compress(&data).unwrap()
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

criterion_group!(
    benches,
    bench_compression_levels,
    bench_decompression_levels,
    bench_compression_data_sizes,
    bench_compressibility,
    bench_compress_decompress_cycle,
    bench_adaptive_compression,
    bench_compression_ratio_calculation,
    bench_concurrent_compression,
);

criterion_main!(benches);