//! Memory layout constants for the Sv39 user address space (lab4).

/// User program virtual base (all apps are linked at this address).
pub const USER_CODE_BASE: usize = 0x1_0000;
/// User stack top virtual address.
pub const USER_STACK_TOP: usize = 0x1000_0000;
/// Number of 4K pages mapped for each user stack.
pub const USER_STACK_PAGES: usize = 16;
/// Bottom of the user stack mapping.
pub const USER_STACK_BOTTOM: usize = USER_STACK_TOP - USER_STACK_PAGES * 4096;
/// Maximum number of simultaneously resident tasks.
pub const MAX_TASKS: usize = 16;
