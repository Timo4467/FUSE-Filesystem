//! Copy-on-Write implementation for snapshots.
//! 
//! Tracks which blocks have been modified and creates copies on write. 

use dashmap::DashMap;

use crate::error::Result;

/// Copy-on-Write entry
#[derive(Debug, Clone)]
struct CowEntry {
    /// Original chunk hash
    original:  [u8; 32],

    /// Modified chunk hash (if modified)
    modified: Option<[u8; 32]>,

    /// Reference count
    refcount: u64,
}

/// Copy-on-Write manager
pub struct CowManager {
    /// CoW entries (inode -> chunk_index -> entry)
    entries: DashMap<u64, DashMap<usize, CowEntry>>,
}

impl CowManager {
    /// Create a new CoW manager
    pub fn new() -> Self {
        Self {
            entries: DashMap::new(),
        }
    }

    /// Mark a chunk for CoW
    pub fn mark_cow(&self, ino: u64, chunk_index: usize, original: [u8; 32]) -> Result<()> {
        let inode_entries = self.entries.entry(ino).or_insert_with(DashMap::new);

        inode_entries.insert(
            chunk_index,
            CowEntry {
                original,
                modified: None,
                refcount: 1,
            },
        );

        Ok(())
    }

    /// Get chunk hash (returns modified if exists, otherwise original)
    pub fn get_chunk(&self, ino:  u64, chunk_index: usize) -> Option<[u8; 32]> {
        if let Some(inode_entries) = self.entries.get(&ino) {
            if let Some(entry) = inode_entries.get(&chunk_index) {
                return Some(entry.modified.unwrap_or(entry.original));
            }
        }
        None
    }

    /// Mark chunk as modified
    pub fn mark_modified(&self, ino: u64, chunk_index: usize, new_hash: [u8; 32]) -> Result<()> {
        if let Some(inode_entries) = self.entries.get(&ino) {
            if let Some(mut entry) = inode_entries.get_mut(&chunk_index) {
                entry.modified = Some(new_hash);
            }
        }
        Ok(())
    }

    /// Check if chunk is modified
    pub fn is_modified(&self, ino: u64, chunk_index: usize) -> bool {
        if let Some(inode_entries) = self.entries.get(&ino) {
            if let Some(entry) = inode_entries.get(&chunk_index) {
                return entry.modified.is_some();
            }
        }
        false
    }

    /// Clear CoW entries for inode
    pub fn clear_inode(&self, ino: u64) -> Result<()> {
        self.entries.remove(&ino);
        Ok(())
    }

    /// Get statistics
    pub fn stats(&self) -> CowStats {
        let mut total_entries = 0;
        let mut modified_entries = 0;

        for inode_entries in self.entries. iter() {
            for entry in inode_entries.value().iter() {
                total_entries += 1;
                if entry.value().modified.is_some() {
                    modified_entries += 1;
                }
            }
        }

        CowStats {
            total_entries,
            modified_entries,
        }
    }
}

impl Default for CowManager {
    fn default() -> Self {
        Self::new()
    }
}

/// CoW statistics
#[derive(Debug, Clone, Copy)]
pub struct CowStats {
    pub total_entries: usize,
    pub modified_entries: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cow_basic() {
        let manager = CowManager::new();
        let hash = [1u8; 32];

        manager.mark_cow(1, 0, hash).unwrap();
        assert_eq!(manager.get_chunk(1, 0), Some(hash));
    }

    #[test]
    fn test_cow_modified() {
        let manager = CowManager::new();
        let original = [1u8; 32];
        let modified = [2u8; 32];

        manager.mark_cow(1, 0, original).unwrap();
        manager.mark_modified(1, 0, modified).unwrap();

        assert_eq!(manager.get_chunk(1, 0), Some(modified));
        assert!(manager.is_modified(1, 0));
    }

    #[test]
    fn test_cow_clear() {
        let manager = CowManager::new();
        let hash = [1u8; 32];

        manager.mark_cow(1, 0, hash).unwrap();
        manager.clear_inode(1).unwrap();

        assert_eq!(manager.get_chunk(1, 0), None);
    }

    #[test]
    fn test_cow_stats() {
        let manager = CowManager::new();

        manager.mark_cow(1, 0, [1u8; 32]).unwrap();
        manager.mark_cow(1, 1, [2u8; 32]).unwrap();
        manager.mark_modified(1, 0, [3u8; 32]).unwrap();

        let stats = manager. stats();
        assert_eq!(stats.total_entries, 2);
        assert_eq!(stats.modified_entries, 1);
    }
}