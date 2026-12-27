//! Fixed teaching memory layout used before paging is introduced in lab4.

/// Base address of the user task area.
pub const USER_BASE: usize = 0x8040_0000;
/// Per-task physical slot size: code at the bottom, stack growing from the top.
pub const USER_TASK_SLOT: usize = 0x40000;
/// Maximum number of simultaneously resident tasks.
pub const MAX_TASKS: usize = 16;
/// End of the user task area.
pub const USER_END: usize = USER_BASE + USER_TASK_SLOT * MAX_TASKS;
/// Gap kept between the task stack top and the slot end.
pub const USER_STACK_MARGIN: usize = 16;
