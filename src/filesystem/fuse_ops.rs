//!  FUSE operation implementations.

use fuser::{
    FileAttr, FileType, Filesystem, ReplyAttr, ReplyData, ReplyDirectory, ReplyEntry,
    ReplyWrite, Request,
};
use libc::{ENOENT, ENOSYS};
use std::ffi::OsStr;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::config::Config;
use crate::filesystem::inode::InodeTable;
use crate::snapshot::SnapshotManager;
use crate::storage::{InodeMetadata, StorageManager};
use crate::utils;

/// FUSE filesystem implementation
pub struct FuseFilesystem {
    storage: Arc<StorageManager>,
    inodes: Arc<InodeTable>,
    snapshots: Arc<SnapshotManager>,
    config: Config,
}

impl FuseFilesystem {
    pub fn new(
        storage: Arc<StorageManager>,
        inodes: Arc<InodeTable>,
        snapshots: Arc<SnapshotManager>,
        config: Config,
    ) -> Self {
        Self {
            storage,
            inodes,
            snapshots,
            config,
        }
    }

    /// Convert inode metadata to file attributes
    fn inode_to_attr(&self, inode: &InodeMetadata) -> FileAttr {
        let kind = if inode.mode & libc::S_IFDIR != 0 {
            FileType::Directory
        } else if inode.mode & libc:: S_IFREG != 0 {
            FileType::RegularFile
        } else if inode.mode & libc::S_IFLNK != 0 {
            FileType:: Symlink
        } else {
            FileType::RegularFile
        };

        FileAttr {
            ino:  inode.ino,
            size: inode.size,
            blocks: (inode.size + 511) / 512,
            atime: SystemTime:: UNIX_EPOCH + Duration::from_secs(inode.atime),
            mtime: SystemTime::UNIX_EPOCH + Duration::from_secs(inode.mtime),
            ctime: SystemTime::UNIX_EPOCH + Duration::from_secs(inode.ctime),
            crtime: SystemTime:: UNIX_EPOCH + Duration:: from_secs(inode. crtime),
            kind,
            perm: (inode.mode & 0o777) as u16,
            nlink: inode.nlink,
            uid: inode.uid,
            gid: inode.gid,
            rdev: 0,
            blksize: 4096,
            flags: 0,
        }
    }
}

impl Filesystem for FuseFilesystem {
    fn lookup(&mut self, _req: &Request, parent: u64, name: &OsStr, reply: ReplyEntry) {
        let name_str = match name.to_str() {
            Some(s) => s,
            None => {
                reply.error(ENOENT);
                return;
            }
        };

        let parent_inode = match self.storage.metadata().get(parent) {
            Some(inode) => inode,
            None => {
                reply.error(ENOENT);
                return;
            }
        };

        // Search for child
        for child_name in &parent_inode.children {
            if child_name == name_str {
                // Found - need to get child inode (simplified - would need path->inode mapping)
                // For now, reply with error
                reply.error(ENOSYS);
                return;
            }
        }

        reply.error(ENOENT);
    }

    fn getattr(&mut self, _req: &Request, ino: u64, reply: ReplyAttr) {
        if let Some(inode) = self.storage.metadata().get(ino) {
            let attr = self.inode_to_attr(&inode);
            reply.attr(&Duration::from_secs(1), &attr);
        } else {
            reply.error(ENOENT);
        }
    }

    fn read(
        &mut self,
        _req: &Request,
        ino: u64,
        _fh: u64,
        offset: i64,
        size: u32,
        _flags: i32,
        _lock_owner: Option<u64>,
        reply: ReplyData,
    ) {
        let inode = match self.storage.metadata().get(ino) {
            Some(inode) => inode,
            None => {
                reply. error(ENOENT);
                return;
            }
        };

        // Retrieve data from chunks
        let data = match self.storage.retrieve(&inode.chunks) {
            Ok(data) => data,
            Err(_) => {
                reply.error(libc::EIO);
                return;
            }
        };

        let offset = offset as usize;
        let end = (offset + size as usize).min(data.len());

        if offset >= data.len() {
            reply.data(&[]);
        } else {
            reply.data(&data[offset..end]);
        }
    }

    fn write(
        &mut self,
        _req: &Request,
        ino: u64,
        _fh:  u64,
        offset: i64,
        data: &[u8],
        _write_flags: u32,
        _flags: i32,
        _lock_owner: Option<u64>,
        reply: ReplyWrite,
    ) {
        if self.config.filesystem.read_only {
            reply.error(libc::EROFS);
            return;
        }

        let mut inode = match self.storage. metadata().get(ino) {
            Some(inode) => inode,
            None => {
                reply.error(ENOENT);
                return;
            }
        };

        // Retrieve existing data
        let mut file_data = match self.storage.retrieve(&inode.chunks) {
            Ok(data) => data,
            Err(_) => Vec::new(),
        };

        // Expand if necessary
        let offset = offset as usize;
        if offset + data.len() > file_data.len() {
            file_data.resize(offset + data.len(), 0);
        }

        // Write new data
        file_data[offset..offset + data.len()].copy_from_slice(data);

        // Delete old chunks
        if ! inode.chunks.is_empty() {
            if let Err(_) = self.storage.delete(&inode.chunks) {
                reply.error(libc::EIO);
                return;
            }
        }

        // Store new data
        let new_chunks = match self.storage.store(&file_data) {
            Ok(chunks) => chunks,
            Err(_) => {
                reply.error(libc::EIO);
                return;
            }
        };

        // Update inode
        inode.chunks = new_chunks;
        inode.size = file_data.len() as u64;
        inode.mtime = utils::current_timestamp();
        inode.ctime = utils::current_timestamp();

        self.storage.metadata().put(ino, inode);

        reply.written(data.len() as u32);
    }

    fn readdir(
        &mut self,
        _req: &Request,
        ino: u64,
        _fh: u64,
        offset: i64,
        mut reply: ReplyDirectory,
    ) {
        let inode = match self.storage.metadata().get(ino) {
            Some(inode) => inode,
            None => {
                reply.error(ENOENT);
                return;
            }
        };

        let entries = vec![
            (ino, FileType::Directory, ". "),
            (ino, FileType::Directory, ".."),
        ];

        for (i, entry) in entries.iter().enumerate().skip(offset as usize) {
            if reply.add(entry. 0, (i + 1) as i64, entry.1, entry.2) {
                break;
            }
        }

        reply.ok();
    }
}