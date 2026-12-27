//! Platform discovery from boot arguments and the device tree.

pub mod fdt;
pub mod timer;

/// Boot-time platform information shared by the QEMU/VF2-compatible kernel.
pub struct BootInfo {
    /// Hart id passed in `a0`.
    pub hart_id: usize,
    /// DTB physical address passed in `a1`.
    pub dtb_addr: usize,
    /// Information parsed from the DTB.
    pub fdt: fdt::FdtInfo,
}

/// Parse the DTB supplied by the firmware.
pub fn discover(hart_id: usize, dtb_addr: usize) -> BootInfo {
    let fdt = match fdt::parse(dtb_addr) {
        Ok(fdt) => fdt,
        Err(e) => {
            crate::println!("[kernel] invalid DTB at {:#x}: {:?}", dtb_addr, e);
            crate::sbi::shutdown();
        }
    };
    BootInfo {
        hart_id,
        dtb_addr,
        fdt,
    }
}
