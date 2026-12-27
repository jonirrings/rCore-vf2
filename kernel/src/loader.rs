//! Minimal ELF64 loader for user applications on Sv39.

use core::cell::UnsafeCell;

use crate::config::{USER_STACK_BOTTOM, USER_STACK_PAGES, USER_STACK_TOP};
use crate::fs;
use crate::paging;
use crate::pmm::{self, PAGE_SIZE};

/// Result of loading one ELF application into a fresh page table.
pub struct LoadedApp {
    /// ELF entry point virtual address.
    pub entry: usize,
    /// Physical address of the task's page-table root.
    pub root: usize,
}

const ELF_BUF_SIZE: usize = 64 * 1024;

struct ElfBuf(UnsafeCell<[u8; ELF_BUF_SIZE]>);

unsafe impl Sync for ElfBuf {}

static ELF_BUF: ElfBuf = ElfBuf(UnsafeCell::new([0; ELF_BUF_SIZE]));

fn rd_u16(data: &[u8], off: usize) -> Option<u16> {
    let b = data.get(off..off + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn rd_u32(data: &[u8], off: usize) -> Option<u32> {
    let b = data.get(off..off + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn rd_u64(data: &[u8], off: usize) -> Option<u64> {
    let b = data.get(off..off + 8)?;
    Some(u64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

fn align_down(v: usize, align: usize) -> usize {
    v & !(align - 1)
}

fn align_up(v: usize, align: usize) -> usize {
    (v + align - 1) & !(align - 1)
}

/// Load an ELF file from the mounted easy-fs root filesystem.
pub fn load_elf_by_name(name: &str) -> Result<LoadedApp, &'static str> {
    let buf = unsafe { &mut *ELF_BUF.0.get() };
    let size = fs::read_file(name, buf).ok_or("file not found")?;
    load_elf(&buf[..size])
}

/// Parse an ELF64 RISC-V executable and map its segments into a new page table.
pub fn load_elf(elf: &[u8]) -> Result<LoadedApp, &'static str> {
    if elf.len() < 64 || &elf[..4] != b"\x7fELF" {
        return Err("not an ELF file");
    }
    if elf[4] != 2 || elf[5] != 1 {
        return Err("not a 64-bit little-endian ELF");
    }
    if rd_u16(elf, 18) != Some(243) {
        return Err("not a RISC-V ELF");
    }
    let entry = rd_u64(elf, 24).ok_or("truncated ELF header")? as usize;
    let phoff = rd_u64(elf, 32).ok_or("truncated ELF header")? as usize;
    let phentsize = rd_u16(elf, 54).ok_or("truncated ELF header")? as usize;
    let phnum = rd_u16(elf, 56).ok_or("truncated ELF header")? as usize;
    if phentsize < 56 {
        return Err("invalid program header size");
    }

    let root = paging::create_user_root().ok_or("out of frames for page table")?;

    for idx in 0..phnum {
        let ph = phoff + idx * phentsize;
        let p_type = rd_u32(elf, ph).ok_or("truncated program header")?;
        if p_type != 1 {
            continue;
        }
        let p_flags = rd_u32(elf, ph + 4).ok_or("truncated program header")?;
        let p_offset = rd_u64(elf, ph + 8).ok_or("truncated program header")? as usize;
        let p_vaddr = rd_u64(elf, ph + 16).ok_or("truncated program header")? as usize;
        let p_filesz = rd_u64(elf, ph + 32).ok_or("truncated program header")? as usize;
        let p_memsz = rd_u64(elf, ph + 40).ok_or("truncated program header")? as usize;
        if p_filesz > p_memsz || p_offset.checked_add(p_filesz).map_or(true, |e| e > elf.len()) {
            return Err("invalid PT_LOAD segment");
        }
        if p_memsz == 0 {
            continue;
        }
        let seg_end = p_vaddr.checked_add(p_memsz).ok_or("segment overflow")?;
        if p_vaddr < crate::config::USER_CODE_BASE {
            return Err("segment below user code base");
        }
        let r = p_flags & 4 != 0;
        let w = p_flags & 2 != 0;
        let x = p_flags & 1 != 0;
        let mut page = align_down(p_vaddr, PAGE_SIZE);
        let end = align_up(seg_end, PAGE_SIZE);
        while page < end {
            let Some(frame) = pmm::alloc_frame() else {
                return Err("out of frames for ELF segment");
            };
            let page_end = page + PAGE_SIZE;
            let copy_start = core::cmp::max(page, p_vaddr);
            let copy_end = core::cmp::min(page_end, p_vaddr + p_filesz);
            if copy_start < copy_end {
                let src_off = p_offset + (copy_start - p_vaddr);
                let dst_off = copy_start - page;
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        elf.as_ptr().add(src_off),
                        (frame + dst_off) as *mut u8,
                        copy_end - copy_start,
                    );
                }
            }
            if !paging::map_user_page(root, page, frame, r, w, x) {
                return Err("failed to map ELF page");
            }
            page += PAGE_SIZE;
        }
    }

    for i in 0..USER_STACK_PAGES {
        let Some(frame) = pmm::alloc_frame() else {
            return Err("out of frames for user stack");
        };
        let va = USER_STACK_TOP - (i + 1) * PAGE_SIZE;
        debug_assert!(va >= USER_STACK_BOTTOM);
        if !paging::map_user_page(root, va, frame, true, true, false) {
            return Err("failed to map user stack");
        }
    }
    // U74 I-cache is not coherent with data writes: flush instruction cache
    // before returning to user mode on real hardware.
    unsafe {
        core::arch::asm!("fence.i", options(nostack, preserves_flags));
    }
    Ok(LoadedApp { entry, root })
}
