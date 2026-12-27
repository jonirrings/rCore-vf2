//! Tiny read-only easy-fs implementation for lab6.
//!
//! On-disk layout (512-byte blocks):
//! - block 0: superblock
//! - blocks 1..=4: root directory entries (32 entries, 64 bytes each)
//! - blocks 5..: file data, each file stored in contiguous blocks

#![no_std]

/// Filesystem block size.
pub const BLOCK_SIZE: usize = 512;
/// Superblock magic "EAS6" in little-endian.
pub const MAGIC: u32 = 0x3645_4153;
/// On-disk format version.
pub const VERSION: u32 = 1;
/// First block of the root directory.
pub const DIR_START_BLOCK: usize = 1;
/// Number of blocks reserved for the root directory.
pub const DIR_BLOCKS: usize = 4;
/// Maximum number of files in the root directory.
pub const MAX_FILES: usize = 32;
/// First data block after the root directory.
pub const DATA_START_BLOCK: usize = DIR_START_BLOCK + DIR_BLOCKS;
/// Maximum file name bytes including the trailing NUL.
pub const NAME_LEN: usize = 32;
/// Size of one directory entry.
pub const ENTRY_SIZE: usize = 64;
/// Entries per directory block.
pub const ENTRIES_PER_BLOCK: usize = BLOCK_SIZE / ENTRY_SIZE;

/// Block device abstraction used by the filesystem.
pub trait BlockDevice {
    /// Read one 512-byte block; return false if out of range.
    fn read_block(&self, block_id: usize, block: &mut [u8; BLOCK_SIZE]) -> bool;
}

/// Metadata of one file in the root directory.
#[derive(Clone, Copy)]
pub struct FileInfo {
    /// NUL-padded file name.
    pub name: [u8; NAME_LEN],
    /// File size in bytes.
    pub size: usize,
    /// First data block.
    pub first_block: usize,
    /// Number of data blocks allocated.
    pub block_count: usize,
}

impl FileInfo {
    /// File name as a string slice (up to the first NUL).
    pub fn name_str(&self) -> &str {
        let len = self
            .name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.name.len());
        core::str::from_utf8(&self.name[..len]).unwrap_or("")
    }
}

/// Mounted easy-fs instance.
pub struct EasyFs<D: BlockDevice> {
    device: D,
    pub total_blocks: usize,
    pub file_count: usize,
}

fn rd_u32(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

impl<D: BlockDevice> EasyFs<D> {
    /// Mount a filesystem from `device`.
    pub fn new(device: D) -> Option<Self> {
        let mut block = [0u8; BLOCK_SIZE];
        if !device.read_block(0, &mut block) {
            return None;
        }
        if rd_u32(&block, 0) != MAGIC || rd_u32(&block, 4) != VERSION {
            return None;
        }
        if rd_u32(&block, 8) as usize != BLOCK_SIZE {
            return None;
        }
        let total_blocks = rd_u32(&block, 12) as usize;
        let file_count = rd_u32(&block, 16) as usize;
        if file_count > MAX_FILES || total_blocks < DATA_START_BLOCK {
            return None;
        }
        Some(Self {
            device,
            total_blocks,
            file_count,
        })
    }

    /// Read directory entry `index`.
    pub fn entry(&self, index: usize) -> Option<FileInfo> {
        if index >= self.file_count {
            return None;
        }
        let byte_off = index * ENTRY_SIZE;
        let block_id = DIR_START_BLOCK + byte_off / BLOCK_SIZE;
        let off = byte_off % BLOCK_SIZE;
        let mut block = [0u8; BLOCK_SIZE];
        if !self.device.read_block(block_id, &mut block) {
            return None;
        }
        let mut name = [0u8; NAME_LEN];
        name.copy_from_slice(&block[off..off + NAME_LEN]);
        let first_block = rd_u32(&block, off + 32) as usize;
        let block_count = rd_u32(&block, off + 36) as usize;
        let size = rd_u32(&block, off + 40) as usize;
        Some(FileInfo {
            name,
            size,
            first_block,
            block_count,
        })
    }

    /// Find a file by name.
    pub fn find(&self, name: &str) -> Option<FileInfo> {
        for i in 0..self.file_count {
            if let Some(info) = self.entry(i) {
                if info.name_str() == name {
                    return Some(info);
                }
            }
        }
        None
    }

    /// Iterate over all files in the root directory.
    pub fn for_each<F: FnMut(&FileInfo)>(&self, mut f: F) {
        for i in 0..self.file_count {
            if let Some(info) = self.entry(i) {
                f(&info);
            }
        }
    }

    /// Read up to `buf.len()` bytes at `offset` from a file.
    pub fn read_at(&self, file: &FileInfo, offset: usize, buf: &mut [u8]) -> usize {
        if offset >= file.size || buf.is_empty() {
            return 0;
        }
        let to_read = core::cmp::min(buf.len(), file.size - offset);
        let mut done = 0usize;
        let mut cur = offset;
        while done < to_read {
            let block_index = cur / BLOCK_SIZE;
            let in_block = cur % BLOCK_SIZE;
            if block_index >= file.block_count {
                break;
            }
            let mut block = [0u8; BLOCK_SIZE];
            if !self
                .device
                .read_block(file.first_block + block_index, &mut block)
            {
                break;
            }
            let chunk = core::cmp::min(BLOCK_SIZE - in_block, to_read - done);
            buf[done..done + chunk].copy_from_slice(&block[in_block..in_block + chunk]);
            done += chunk;
            cur += chunk;
        }
        done
    }

    /// Read a whole file into `buf`, returning the number of bytes copied.
    pub fn read_file(&self, name: &str, buf: &mut [u8]) -> Option<usize> {
        let info = self.find(name)?;
        Some(self.read_at(&info, 0, buf))
    }
}
