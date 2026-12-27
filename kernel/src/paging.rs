//! Sv39 paging: kernel identity map plus per-task user page tables.

use core::arch::asm;
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::pmm::{self, PAGE_SIZE};

const PTE_V: usize = 1 << 0;
const PTE_R: usize = 1 << 1;
const PTE_W: usize = 1 << 2;
const PTE_X: usize = 1 << 3;
const PTE_U: usize = 1 << 4;
const PTE_A: usize = 1 << 6;
const PTE_D: usize = 1 << 7;

const KERNEL_BASE: usize = 0x8020_0000;
const HUGE_PAGE: usize = 2 * 1024 * 1024;

static IDENTITY_END: AtomicUsize = AtomicUsize::new(0);
static ACTIVE_ROOT: AtomicUsize = AtomicUsize::new(0);
static INITRD_START: AtomicUsize = AtomicUsize::new(0);
static INITRD_END: AtomicUsize = AtomicUsize::new(0);

/// Initialise the kernel identity mapping range end and optional initrd range.
pub fn init(identity_end: usize, initrd: Option<(u64, u64)>) {
    let end = identity_end & !(HUGE_PAGE - 1);
    IDENTITY_END.store(end, Ordering::Relaxed);
    if let Some((s, e)) = initrd {
        INITRD_START.store(s as usize, Ordering::Relaxed);
        INITRD_END.store(e as usize, Ordering::Relaxed);
    }
    crate::println!(
        "[kernel] paging: Sv39 kernel identity map {:#x}..{:#x}",
        KERNEL_BASE,
        end
    );
}

fn pte_pa(pte: usize) -> usize {
    let ppn = ((pte as u64 >> 10) & ((1u64 << 44) - 1)) as usize;
    ppn << 12
}

fn make_pte(pa: usize, flags: usize) -> usize {
    ((pa >> 12) << 10) | flags
}

fn table_at(pa: usize) -> *mut usize {
    pa as *mut usize
}

fn vpn(va: usize, level: usize) -> usize {
    (va >> (12 + 9 * level)) & 0x1ff
}

/// Map one 4K user page.
pub fn map_page(root: usize, va: usize, pa: usize, flags: usize) -> bool {
    let mut table = root;
    for level in (1..=2).rev() {
        let idx = vpn(va, level);
        let entry = unsafe { &mut *table_at(table).add(idx) };
        if *entry & PTE_V == 0 {
            let Some(next) = pmm::alloc_frame() else {
                return false;
            };
            *entry = make_pte(next, PTE_V);
            table = next;
        } else {
            table = pte_pa(*entry);
        }
    }
    let idx = vpn(va, 0);
    let entry = unsafe { &mut *table_at(table).add(idx) };
    if *entry & PTE_V != 0 {
        return true;
    }
    *entry = make_pte(pa, flags | PTE_V | PTE_A | PTE_D);
    true
}

/// Map an already-allocated page with user permissions.
pub fn map_user_page(root: usize, va: usize, pa: usize, r: bool, w: bool, x: bool) -> bool {
    let mut flags = PTE_U;
    if r {
        flags |= PTE_R;
    }
    if w {
        flags |= PTE_W;
    }
    if x {
        flags |= PTE_X;
    }
    map_page(root, va, pa, flags)
}

fn map_kernel_identity(root: usize) {
    let end = IDENTITY_END.load(Ordering::Relaxed);
    let mut pa = KERNEL_BASE;
    while pa < end {
        let idx2 = vpn(pa, 2);
        let l1 = unsafe { &mut *table_at(root).add(idx2) };
        let l1_table = if *l1 & PTE_V == 0 {
            let Some(next) = pmm::alloc_frame() else {
                crate::println!("[kernel] paging: out of frames for kernel map");
                crate::sbi::shutdown();
            };
            *l1 = make_pte(next, PTE_V);
            next
        } else {
            pte_pa(*l1)
        };
        let idx1 = vpn(pa, 1);
        let entry = unsafe { &mut *table_at(l1_table).add(idx1) };
        *entry = make_pte(pa, PTE_V | PTE_R | PTE_W | PTE_X | PTE_A | PTE_D);
        pa += HUGE_PAGE;
    }
    // Map initrd 4K pages if it lies outside the kernel identity huge-page window.
    let i_start = INITRD_START.load(Ordering::Relaxed) & !(PAGE_SIZE - 1);
    let i_end = (INITRD_END.load(Ordering::Relaxed) + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
    if i_end > i_start && !(i_start >= KERNEL_BASE && i_end <= end) {
        let mut pa = i_start;
        while pa < i_end {
            if !map_page(root, pa, pa, PTE_R | PTE_W) {
                crate::println!("[kernel] paging: failed to map initrd page {:#x}", pa);
                break;
            }
            pa += PAGE_SIZE;
        }
    }
}

/// Create a new Sv39 root table with the shared kernel identity mapping.
pub fn create_user_root() -> Option<usize> {
    let root = pmm::alloc_frame()?;
    map_kernel_identity(root);
    Some(root)
}

/// Switch the active Sv39 page table root.
pub fn activate(root: usize) {
    let satp = (8usize << 60) | (root >> 12);
    ACTIVE_ROOT.store(root, Ordering::Relaxed);
    unsafe {
        asm!("csrw satp, {satp}", "sfence.vma", satp = in(reg) satp, options(nostack, preserves_flags));
    }
}

fn walk(root: usize, va: usize) -> Option<(usize, usize)> {
    let mut table = root;
    for level in (1..=2).rev() {
        let idx = vpn(va, level);
        let pte = unsafe { *table_at(table).add(idx) };
        if pte & PTE_V == 0 {
            return None;
        }
        if pte & (PTE_R | PTE_W | PTE_X) != 0 {
            return None;
        }
        table = pte_pa(pte);
    }
    let idx = vpn(va, 0);
    let pte = unsafe { *table_at(table).add(idx) };
    if pte & PTE_V == 0 || pte & (PTE_R | PTE_W | PTE_X) == 0 {
        return None;
    }
    Some((pte, pte_pa(pte)))
}

/// Check that `va` translates to a user-accessible page.
pub fn is_user_mapped(va: usize) -> bool {
    let root = ACTIVE_ROOT.load(Ordering::Relaxed);
    if root == 0 {
        return false;
    }
    matches!(walk(root, va), Some((pte, _)) if pte & PTE_U != 0)
}

/// Check that every page covering `[va, va+len)` is a mapped user page.
pub fn is_user_mapped_range(va: usize, len: usize) -> bool {
    if ACTIVE_ROOT.load(Ordering::Relaxed) == 0 {
        return false;
    }
    let Some(end) = va.checked_add(len) else {
        return false;
    };
    let mut page = va & !(PAGE_SIZE - 1);
    while page < end {
        if !is_user_mapped(page) {
            return false;
        }
        page = page.saturating_add(PAGE_SIZE);
    }
    true
}

/// Check that every byte of `[va, va+len)` is in a writable user page.
pub fn is_user_writable(va: usize, len: usize) -> bool {
    let root = ACTIVE_ROOT.load(Ordering::Relaxed);
    if root == 0 {
        return false;
    }
    let Some(end) = va.checked_add(len) else {
        return false;
    };
    let mut page = va & !(PAGE_SIZE - 1);
    while page < end {
        match walk(root, page) {
            Some((pte, _)) if pte & PTE_U != 0 && pte & PTE_W != 0 => {}
            _ => return false,
        }
        page = page.saturating_add(PAGE_SIZE);
    }
    true
}

fn clone_walk(
    src_table: usize,
    new_root: usize,
    level: usize,
    va_prefix: usize,
) -> bool {
    let entries = src_table as *const usize;
    for i in 0..512 {
        let pte = unsafe { *entries.add(i) };
        if pte & PTE_V == 0 {
            continue;
        }
        let va = va_prefix | (i << (12 + 9 * level));
        let is_leaf = pte & (PTE_R | PTE_W | PTE_X) != 0;
        if is_leaf {
            if level == 0 && pte & PTE_U != 0 {
                let Some(frame) = pmm::alloc_frame() else {
                    return false;
                };
                let src_pa = pte_pa(pte);
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        src_pa as *const u8,
                        frame as *mut u8,
                        PAGE_SIZE,
                    );
                }
                let flags = pte & (PTE_R | PTE_W | PTE_X | PTE_U);
                if !map_page(new_root, va, frame, flags) {
                    return false;
                }
            }
        } else if level > 0 {
            let child = pte_pa(pte);
            if !clone_walk(child, new_root, level - 1, va) {
                return false;
            }
        }
    }
    true
}

/// Clone all user mappings from `src_root` into a fresh address space.
pub fn clone_user_space(src_root: usize) -> Option<usize> {
    let new_root = create_user_root()?;
    if !clone_walk(src_root, new_root, 2, 0) {
        free_user_space(new_root);
        return None;
    }
    // Fork copied executable pages into new physical frames; U74 needs an
    // instruction-cache flush before the child executes them.
    unsafe {
        core::arch::asm!("fence.i", options(nostack, preserves_flags));
    }
    Some(new_root)
}

fn free_walk(table: usize, level: usize) {
    let entries = table as *mut usize;
    for i in 0..512 {
        let pte = unsafe { *entries.add(i) };
        if pte & PTE_V == 0 {
            continue;
        }
        let is_leaf = pte & (PTE_R | PTE_W | PTE_X) != 0;
        if is_leaf {
            if level == 0 && pte & PTE_U != 0 {
                pmm::free_frame(pte_pa(pte));
            }
        } else if level > 0 {
            let child = pte_pa(pte);
            free_walk(child, level - 1);
            pmm::free_frame(child);
        }
    }
}

/// Free all user frames and page tables owned by a task address space.
pub fn free_user_space(root: usize) {
    if root == 0 {
        return;
    }
    free_walk(root, 2);
    pmm::free_frame(root);
}

/// Translate a virtual address using the active user page table (debug helper)./// Translate a virtual address using the active user page table (debug helper).
#[allow(dead_code)]
pub fn translate(va: usize) -> Option<usize> {
    let root = ACTIVE_ROOT.load(Ordering::Relaxed);
    walk(root, va).map(|(_, pa)| (pa & !(PAGE_SIZE - 1)) | (va & (PAGE_SIZE - 1)))
}
