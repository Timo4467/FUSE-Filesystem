//! Inode management for the filesystem. 

use dashmap::DashMap;

/// File handle
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileHandle(pub u64);

/// Inode table
///
/// Tracks active inodes and their open file handles.
pub struct InodeTable {
    /// Active inodes
    active: DashMap<u64, InodeEntry>,

    /// Next file handle
    next_fh: std::sync::atomic::AtomicU64,
}

/// Inode entry
#[derive(Debug, Clone)]
struct InodeEntry {
    /// Reference count
    refcount: u64,

    /// Open file handles
    handles: Vec<FileHandle>,
}

impl InodeTable {
    /// Create a new inode table
    pub fn new() -> Self {
        Self {
            active: DashMap::new(),
            next_fh: std:: sync::atomic::AtomicU64::new(1),
        }
    }

    /// Insert an inode
    pub fn insert(&self, ino: u64) {
        self.active.insert(
            ino,
            InodeEntry {
                refcount: 1,
                handles: vec![],
            },
        );
    }

    /// Remove an inode
    pub fn remove(&self, ino: u64) {
        self.active. remove(&ino);
    }

    /// Check if inode is active
    pub fn contains(&self, ino: u64) -> bool {
        self. active.contains_key(&ino)
    }

    /// Increment refcount
    pub fn inc_refcount(&self, ino: u64) {
        if let Some(mut entry) = self.active.get_mut(&ino) {
            entry.refcount += 1;
        }
    }

    /// Decrement refcount
    pub fn dec_refcount(&self, ino: u64) -> u64 {
        if let Some(mut entry) = self.active.get_mut(&ino) {
            if entry.refcount > 0 {
                entry.refcount -= 1;
            }
            entry.refcount
        } else {
            0
        }
    }

    /// Allocate a file handle
    pub fn alloc_handle(&self, ino: u64) -> FileHandle {
        let fh = FileHandle(
            self.next_fh
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst),
        );

        if let Some(mut entry) = self.active.get_mut(&ino) {
            entry.handles.push(fh);
        }

        fh
    }

    /// Release a file handle
    pub fn release_handle(&self, ino: u64, fh:  FileHandle) {
        if let Some(mut entry) = self.active.get_mut(&ino) {
            entry.handles.retain(|&h| h != fh);
        }
    }

    /// Get active inode count
    pub fn len(&self) -> usize {
        self.active.len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }
}

impl Default for InodeTable {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inode_table() {
        let table = InodeTable::new();

        table.insert(1);
        assert!(table.contains(1));

        table.inc_refcount(1);
        assert_eq!(table.dec_refcount(1), 1);

        table.remove(1);
        assert!(!table.contains(1));
    }

    #[test]
    fn test_file_handles() {
        let table = InodeTable::new();

        table.insert(1);

        let fh1 = table.alloc_handle(1);
        let fh2 = table.alloc_handle(1);

        assert_ne!(fh1, fh2);

        table.release_handle(1, fh1);
        table.release_handle(1, fh2);
    }
}