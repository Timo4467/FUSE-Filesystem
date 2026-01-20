//! Cryptography performance benchmarks.

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId, Throughput};
use dedup_fuse::crypto::{AesGcmEncryptor, Encryptor, generate_key, derive_key_from_password, generate_salt};

fn bench_key_generation(c: &mut Criterion) {
    let mut group = c.benchmark_group("key_generation");

    group.bench_function("generate_random_key", |b| {
        b.iter(|| {
            black_box(generate_key())
        });
    });

    group.bench_function("derive_from_password", |b| {
        let password = "SecurePassword123! ";
        let salt = generate_salt();

        b.iter(|| {
            derive_key_from_password(
                black_box(password),
                black_box(&salt),
                black_box(100_000),
            )
            .unwrap()
        });
    });

    group.finish();
}

fn bench_encryption(c: &mut Criterion) {
    let mut group = c. benchmark_group("encryption");

    let key = generate_key();
    let encryptor = AesGcmEncryptor:: new(&key).unwrap();

    for size in [1024, 4096, 16384, 65536, 262144, 1048576].iter() {
        group.throughput(Throughput::Bytes(*size as u64));
        
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let data = vec![0x42u8; size];
            let nonce = encryptor.generate_nonce().unwrap();

            b.iter(|| {
                encryptor.encrypt(black_box(&data), black_box(&nonce)).unwrap()
            });
        });
    }

    group.finish();
}

fn bench_decryption(c: &mut Criterion) {
    let mut group = c.benchmark_group("decryption");

    let key = generate_key();
    let encryptor = AesGcmEncryptor::new(&key).unwrap();

    for size in [1024, 4096, 16384, 65536, 262144, 1048576].iter() {
        group.throughput(Throughput::Bytes(*size as u64));
        
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let data = vec![0x55u8; size];
            let nonce = encryptor.generate_nonce().unwrap();
            let encrypted = encryptor.encrypt(&data, &nonce).unwrap();

            b.iter(|| {
                encryptor
                    .decrypt(black_box(&encrypted), black_box(&nonce))
                    .unwrap()
            });
        });
    }

    group.finish();
}

fn bench_encrypt_decrypt_cycle(c: &mut Criterion) {
    let mut group = c.benchmark_group("encrypt_decrypt_cycle");

    let key = generate_key();
    let encryptor = AesGcmEncryptor:: new(&key).unwrap();

    for size in [4096, 65536, 1048576].iter() {
        group.throughput(Throughput::Bytes(*size as u64 * 2)); // Count both operations
        
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let data = vec![0xAAu8; size];

            b.iter(|| {
                let nonce = encryptor.generate_nonce().unwrap();
                let encrypted = encryptor.encrypt(black_box(&data), &nonce).unwrap();
                let decrypted = encryptor. decrypt(&encrypted, &nonce).unwrap();
                black_box(decrypted)
            });
        });
    }

    group.finish();
}

fn bench_nonce_generation(c: &mut Criterion) {
    let mut group = c.benchmark_group("nonce_generation");

    let key = generate_key();
    let encryptor = AesGcmEncryptor::new(&key).unwrap();

    group.bench_function("generate_nonce", |b| {
        b.iter(|| {
            black_box(encryptor.generate_nonce().unwrap())
        });
    });

    group.finish();
}

fn bench_pbkdf2_iterations(c: &mut Criterion) {
    let mut group = c.benchmark_group("pbkdf2_iterations");

    let password = "TestPassword";
    let salt = generate_salt();

    for iterations in [10_000, 50_000, 100_000, 200_000].iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(iterations),
            iterations,
            |b, &iterations| {
                b.iter(|| {
                    derive_key_from_password(
                        black_box(password),
                        black_box(&salt),
                        black_box(iterations),
                    )
                    .unwrap()
                });
            },
        );
    }

    group.finish();
}

fn bench_concurrent_encryption(c: &mut Criterion) {
    let mut group = c.benchmark_group("concurrent_encryption");
    group.sample_size(10);

    for num_threads in [2, 4, 8].iter() {
        group.bench_with_input(
            BenchmarkId::from_parameter(num_threads),
            num_threads,
            |b, &num_threads| {
                let key = generate_key();
                let encryptor = std::sync::Arc::new(AesGcmEncryptor:: new(&key).unwrap());

                b.iter(|| {
                    let mut handles = vec![];

                    for _ in 0..num_threads {
                        let encryptor_clone = std::sync::Arc::clone(&encryptor);
                        let handle = std::thread::spawn(move || {
                            let data = vec![0x42u8; 4096];
                            let nonce = encryptor_clone.generate_nonce().unwrap();
                            encryptor_clone.encrypt(&data, &nonce).unwrap()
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
    bench_key_generation,
    bench_encryption,
    bench_decryption,
    bench_encrypt_decrypt_cycle,
    bench_nonce_generation,
    bench_pbkdf2_iterations,
    bench_concurrent_encryption,
);

criterion_main!(benches);