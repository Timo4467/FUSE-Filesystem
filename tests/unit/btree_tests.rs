//! Unit tests for B-Tree index implementation.

use dedup_fuse::index::{BTree, Index};

#[test]
fn test_btree_insert_and_get() {
    let mut btree = BTree::new();

    btree.insert(5, "five". to_string()).unwrap();
    btree.insert(2, "two".to_string()).unwrap();
    btree.insert(8, "eight".to_string()).unwrap();

    assert_eq!(btree.get(&5).unwrap(), Some("five". to_string()));
    assert_eq!(btree.get(&2).unwrap(), Some("two".to_string()));
    assert_eq!(btree.get(&8).unwrap(), Some("eight".to_string()));
}

#[test]
fn test_btree_update() {
    let mut btree = BTree::new();

    btree.insert(1, "original".to_string()).unwrap();
    let old = btree.insert(1, "updated".to_string()).unwrap();

    assert_eq!(old, Some("original".to_string()));
    assert_eq!(btree.get(&1).unwrap(), Some("updated".to_string()));
}

#[test]
fn test_btree_remove() {
    let mut btree = BTree::new();

    btree.insert(1, "one".to_string()).unwrap();
    btree.insert(2, "two".to_string()).unwrap();
    btree.insert(3, "three". to_string()).unwrap();

    assert!(btree.contains(&2).unwrap());
    let removed = btree.remove(&2).unwrap();
    assert_eq!(removed, Some("two". to_string()));
    assert!(!btree.contains(&2).unwrap());
    assert_eq!(btree.len(), 2);
}

#[test]
fn test_btree_range() {
    let mut btree = BTree::new();

    for i in 0..20 {
        btree.insert(i, format!("value_{}", i)).unwrap();
    }

    let range = btree.range(5.. 15);
    assert_eq!(range. len(), 10);
    assert_eq!(range[0]. 0, 5);
    assert_eq!(range[9].0, 14);
}

#[test]
fn test_btree_first_and_last() {
    let mut btree = BTree:: new();

    btree.insert(10, "ten".to_string()).unwrap();
    btree.insert(5, "five".to_string()).unwrap();
    btree.insert(15, "fifteen".to_string()).unwrap();
    btree.insert(1, "one".to_string()).unwrap();

    let first = btree.first().unwrap();
    assert_eq!(first.0, 1);
    assert_eq!(first.1, "one");

    let last = btree.last().unwrap();
    assert_eq!(last.0, 15);
    assert_eq!(last. 1, "fifteen");
}

#[test]
fn test_btree_clear() {
    let mut btree = BTree::new();

    for i in 0..100 {
        btree.insert(i, format!("value_{}", i)).unwrap();
    }

    assert_eq!(btree.len(), 100);

    btree.clear();
    assert!(btree.is_empty());
    assert_eq!(btree. len(), 0);
}

#[test]
fn test_btree_keys_and_values() {
    let mut btree = BTree::new();

    btree.insert(1, "a".to_string()).unwrap();
    btree.insert(2, "b".to_string()).unwrap();
    btree.insert(3, "c".to_string()).unwrap();

    let keys = btree.keys();
    assert_eq!(keys, vec![1, 2, 3]);

    let values = btree.values();
    assert_eq!(values, vec!["a", "b", "c"]);
}

#[test]
fn test_btree_iter() {
    let mut btree = BTree::new();

    btree.insert(3, "three".to_string()).unwrap();
    btree.insert(1, "one".to_string()).unwrap();
    btree.insert(2, "two".to_string()).unwrap();

    let items = btree.iter();
    assert_eq!(items. len(), 3);
    
    // Should be in sorted order
    assert_eq!(items[0].0, 1);
    assert_eq!(items[1].0, 2);
    assert_eq!(items[2].0, 3);
}

#[test]
fn test_btree_large_dataset() {
    let mut btree = BTree::new();

    // Insert 10000 elements
    for i in 0.. 10000 {
        btree.insert(i, format!("value_{}", i)).unwrap();
    }

    assert_eq!(btree.len(), 10000);

    // Verify random access
    assert_eq!(btree.get(&5555).unwrap(), Some("value_5555". to_string()));
    assert_eq!(btree.get(&9999).unwrap(), Some("value_9999".to_string()));

    // Remove half
    for i in 0..5000 {
        btree. remove(&i).unwrap();
    }

    assert_eq!(btree.len(), 5000);
}

#[test]
fn test_btree_empty() {
    let btree = BTree: :<i32, String>::new();

    assert!(btree.is_empty());
    assert_eq!(btree.len(), 0);
    assert_eq!(btree.get(&1).unwrap(), None);
    assert! (!btree.contains(&1).unwrap());
}

#[test]
fn test_btree_single_element() {
    let mut btree = BTree::new();

    btree.insert(42, "answer".to_string()).unwrap();

    assert_eq!(btree.len(), 1);
    assert_eq!(btree.first(), Some((42, "answer". to_string())));
    assert_eq!(btree.last(), Some((42, "answer".to_string())));
}