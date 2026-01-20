//! Integration tests for snapshots.

use dedup_fuse:: DedupFilesystem;
use dedup_fuse::Config;
use tempfile::TempDir;

fn test_config() -> (Config, TempDir) {
    let temp_dir = TempDir::new().unwrap();
    let mut config = Config::default();
    config.storage.path = temp_dir.path().to_path_buf();
    config.crypto.enabled = false;
    (config, temp_dir)
}

#[test]
fn test_create_snapshot() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let snapshot_id = fs
        .snapshots()
        .create("test-snapshot". to_string(), 1, "Test snapshot".to_string())
        .unwrap();

    let snapshot = fs.snapshots().get(snapshot_id).unwrap();
    assert_eq!(snapshot.name, "test-snapshot");
    assert_eq!(snapshot.root_ino, 1);
    assert!(snapshot.read_only);
}

#[test]
fn test_list_snapshots() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    fs.snapshots()
        .create("snap1".to_string(), 1, "First". to_string())
        .unwrap();
    fs.snapshots()
        .create("snap2".to_string(), 1, "Second".to_string())
        .unwrap();
    fs.snapshots()
        .create("snap3".to_string(), 1, "Third".to_string())
        .unwrap();

    let list = fs.snapshots().list();
    assert_eq!(list. len(), 3);
}

#[test]
fn test_delete_snapshot() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let id = fs
        .snapshots()
        .create("to-delete".to_string(), 1, "Test".to_string())
        .unwrap();

    fs.snapshots().delete(id).unwrap();

    assert!(fs.snapshots().get(id).is_err());
}

#[test]
fn test_get_snapshot_by_name() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    fs.snapshots()
        .create("named-snap".to_string(), 1, "Test".to_string())
        .unwrap();

    let snapshot = fs.snapshots().get_by_name("named-snap").unwrap();
    assert_eq!(snapshot.name, "named-snap");
}

#[test]
fn test_duplicate_snapshot_name() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    fs.snapshots()
        .create("duplicate". to_string(), 1, "First".to_string())
        .unwrap();

    let result = fs
        .snapshots()
        .create("duplicate".to_string(), 1, "Second".to_string());

    assert!(result.is_err());
}

#[test]
fn test_snapshot_cow() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let cow = fs.snapshots().cow_manager();
    let hash = [1u8; 32];

    cow.mark_cow(1, 0, hash).unwrap();
    assert_eq!(cow.get_chunk(1, 0), Some(hash));

    let modified = [2u8; 32];
    cow.mark_modified(1, 0, modified).unwrap();
    assert_eq!(cow.get_chunk(1, 0), Some(modified));
    assert!(cow.is_modified(1, 0));
}

#[test]
fn test_cow_stats() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let cow = fs.snapshots().cow_manager();

    for i in 0..10 {
        cow.mark_cow(1, i, [i as u8; 32]).unwrap();
    }

    for i in 0..5 {
        cow.mark_modified(1, i, [(i + 100) as u8; 32]).unwrap();
    }

    let stats = cow.stats();
    assert_eq!(stats.total_entries, 10);
    assert_eq!(stats.modified_entries, 5);
}

#[test]
fn test_cow_clear_inode() {
    let (config, _temp) = test_config();
    let fs = DedupFilesystem::new(config).unwrap();

    let cow = fs.snapshots().cow_manager();

    cow.mark_cow(1, 0, [1u8; 32]).unwrap();
    cow.mark_cow(1, 1, [2u8; 32]).unwrap();

    cow.clear_inode(1).unwrap();

    assert_eq!(cow.get_chunk(1, 0), None);
    assert_eq!(cow.get_chunk(1, 1), None);
}