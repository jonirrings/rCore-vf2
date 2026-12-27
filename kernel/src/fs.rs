//! Kernel wrapper around easy-fs mounted on the initrd RAM disk.

use core::cell::UnsafeCell;

use easy_fs::{BlockDevice, EasyFs, BLOCK_SIZE};
pub use easy_fs::FileInfo;

struct RamDisk {
    start: usize,
    end: usize,
}

impl BlockDevice for RamDisk {
    fn read_block(&self, block_id: usize, block: &mut [u8; BLOCK_SIZE]) -> bool {
        let off = match block_id.checked_mul(BLOCK_SIZE) {
            Some(off) => off,
            None => return false,
        };
        let addr = match self.start.checked_add(off) {
            Some(addr) => addr,
            None => return false,
        };
        if addr + BLOCK_SIZE > self.end {
            return false;
        }
        unsafe {
            core::ptr::copy_nonoverlapping(addr as *const u8, block.as_mut_ptr(), BLOCK_SIZE);
        }
        true
    }
}

struct Global(UnsafeCell<Option<EasyFs<RamDisk>>>);

unsafe impl Sync for Global {}

static FS: Global = Global(UnsafeCell::new(None));

/// Mount easy-fs from the initrd physical range.
pub fn init(initrd: Option<(u64, u64)>) {
    let (start, end) = match initrd {
        Some((s, e)) if e > s => (s as usize, e as usize),
        _ => {
            crate::println!("[kernel] easy-fs: no initrd found in /chosen");
            crate::sbi::shutdown();
        }
    };
    let disk = RamDisk { start, end };
    let fs = match EasyFs::new(disk) {
        Some(fs) => fs,
        None => {
            crate::println!(
                "[kernel] easy-fs: invalid filesystem image at {:#x}..{:#x}",
                start,
                end
            );
            crate::sbi::shutdown();
        }
    };
    crate::println!(
        "[kernel] easy-fs: mounted initrd {:#x}..{:#x}, {} blocks, {} files",
        start,
        end,
        fs.total_blocks,
        fs.file_count
    );
    print!("[kernel] easy-fs files:");
    fs.for_each(|info| print!(" {}", info.name_str()));
    println!("");
    unsafe {
        *FS.0.get() = Some(fs);
    }
}

fn mounted() -> &'static EasyFs<RamDisk> {
    unsafe { (*FS.0.get()).as_ref().expect("easy-fs not mounted") }
}

/// Find a file by name.
pub fn find(name: &str) -> Option<FileInfo> {
    mounted().find(name)
}

/// Read at an offset inside a file.
pub fn read_at(info: &FileInfo, offset: usize, buf: &mut [u8]) -> usize {
    mounted().read_at(info, offset, buf)
}

/// Read a whole file into a kernel buffer.
pub fn read_file(name: &str, buf: &mut [u8]) -> Option<usize> {
    mounted().read_file(name, buf)
}

/// Write newline-separated file names into `buf`; returns bytes written.
pub fn list_names(buf: &mut [u8]) -> usize {
    let mut len = 0usize;
    mounted().for_each(|info| {
        let name = info.name_str().as_bytes();
        if len + name.len() + 1 <= buf.len() {
            buf[len..len + name.len()].copy_from_slice(name);
            len += name.len();
            buf[len] = b'\n';
            len += 1;
        }
    });
    len
}
