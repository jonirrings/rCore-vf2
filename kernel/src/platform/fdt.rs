//! Minimal flattened device tree (FDT) parser for early boot information.
//!
//! Only the fields needed by the labs are extracted. All reads are
//! bounds-checked against the DTB header's `totalsize`.

/// Basic platform information extracted from the DTB passed in `a1`.
pub struct FdtInfo {
    /// Total DTB size in bytes from the FDT header.
    pub total_size: usize,
    /// First root `compatible` string.
    pub compatible: [u8; 64],
    /// Valid byte length of `compatible`.
    pub compatible_len: usize,
    /// Root `#address-cells` (defaults to 2 if absent).
    pub address_cells: u32,
    /// Root `#size-cells` (defaults to 2 if absent).
    pub size_cells: u32,
    /// First memory region base address.
    pub memory_base: u64,
    /// First memory region size.
    pub memory_size: u64,
    /// `/cpus/timebase-frequency`.
    pub timebase_frequency: u64,
    /// `/chosen/boot-hartid` if present.
    pub chosen_boot_hart: Option<u64>,
    /// `/chosen` initrd physical range if present.
    pub initrd: Option<(u64, u64)>,
    /// `/reserved-memory` regions (base, size).
    pub reserved: [(u64, u64); 8],
    /// Number of valid entries in `reserved`.
    pub reserved_count: usize,
}

impl FdtInfo {
    /// Root compatible string, or `<invalid>` if it was not ASCII.
    pub fn compatible_str(&self) -> &str {
        core::str::from_utf8(&self.compatible[..self.compatible_len]).unwrap_or("<invalid>")
    }
}

/// Errors returned by the minimal FDT parser.
#[derive(Debug)]
pub enum FdtError {
    /// DTB pointer was null or the header was truncated.
    Truncated,
    /// Bad magic (not `0xd00dfeed`).
    BadMagic,
    /// Structure/strings offsets were outside the DTB.
    BadHeader,
    /// Malformed structure block.
    BadStructure,
    /// Node nesting exceeded the parser stack.
    TooDeep,
    /// No usable `/memory` region was found.
    MissingMemory,
}

/// Parse the DTB at `dtb_addr`.
pub fn parse(dtb_addr: usize) -> Result<FdtInfo, FdtError> {
    if dtb_addr == 0 {
        return Err(FdtError::Truncated);
    }
    let header = unsafe { core::slice::from_raw_parts(dtb_addr as *const u8, 40) };
    let magic = be_u32(header, 0).ok_or(FdtError::Truncated)?;
    if magic != 0xd00d_feed {
        return Err(FdtError::BadMagic);
    }
    let total_size = be_u32(header, 4).ok_or(FdtError::Truncated)? as usize;
    if !(40..=16 * 1024 * 1024).contains(&total_size) {
        return Err(FdtError::BadHeader);
    }
    let data = unsafe { core::slice::from_raw_parts(dtb_addr as *const u8, total_size) };
    let off_struct = be_u32(data, 8).ok_or(FdtError::Truncated)? as usize;
    let off_strings = be_u32(data, 12).ok_or(FdtError::Truncated)? as usize;
    let size_strings = be_u32(data, 32).ok_or(FdtError::Truncated)? as usize;
    let size_struct = be_u32(data, 36).ok_or(FdtError::Truncated)? as usize;
    let struct_end = off_struct
        .checked_add(size_struct)
        .filter(|&end| end <= total_size)
        .ok_or(FdtError::BadHeader)?;
    let strings_end = off_strings
        .checked_add(size_strings)
        .filter(|&end| end <= total_size)
        .ok_or(FdtError::BadHeader)?;

    let mut info = FdtInfo {
        total_size,
        compatible: [0; 64],
        compatible_len: 0,
        address_cells: 2,
        size_cells: 2,
        memory_base: 0,
        memory_size: 0,
        timebase_frequency: 0,
        chosen_boot_hart: None,
        initrd: None,
        reserved: [(0, 0); 8],
        reserved_count: 0,
    };
    let mut found_memory = false;
    let mut initrd_start: Option<u64> = None;
    let mut initrd_end: Option<u64> = None;
    let mut depth = 0usize;
    let mut names: [&[u8]; 16] = [b""; 16];
    let mut pos = off_struct;

    while pos + 4 <= struct_end {
        let token = be_u32(data, pos).ok_or(FdtError::Truncated)?;
        pos += 4;
        match token {
            1 => {
                if depth >= names.len() {
                    return Err(FdtError::TooDeep);
                }
                let (name, next) = cstr_at(data, pos, struct_end).ok_or(FdtError::BadStructure)?;
                names[depth] = name;
                depth += 1;
                pos = align4(next);
            }
            2 => {
                depth = depth.checked_sub(1).ok_or(FdtError::BadStructure)?;
            }
            3 => {
                let len = be_u32(data, pos).ok_or(FdtError::BadStructure)? as usize;
                let nameoff = be_u32(data, pos + 4).ok_or(FdtError::BadStructure)? as usize;
                pos += 8;
                let prop_end = pos.checked_add(len).ok_or(FdtError::BadStructure)?;
                if prop_end > struct_end {
                    return Err(FdtError::BadStructure);
                }
                let prop = &data[pos..prop_end];
                pos = align4(prop_end);
                let pname = str_at(data, off_strings, strings_end, nameoff)
                    .ok_or(FdtError::BadStructure)?;
                if depth == 0 {
                    return Err(FdtError::BadStructure);
                }
                let node = names[depth - 1];
                if depth == 1 {
                    match pname {
                        "#address-cells" => {
                            info.address_cells = prop_u32(prop).unwrap_or(2);
                        }
                        "#size-cells" => {
                            info.size_cells = prop_u32(prop).unwrap_or(2);
                        }
                        "compatible" => {
                            let first = prop.split(|&b| b == 0).next().unwrap_or(&[]);
                            let n = first.len().min(info.compatible.len());
                            info.compatible[..n].copy_from_slice(&first[..n]);
                            info.compatible_len = n;
                        }
                        _ => {}
                    }
                } else if depth == 2 {
                    if eq(node, b"cpus") && pname == "timebase-frequency" {
                        info.timebase_frequency = prop_u32(prop).unwrap_or(0) as u64;
                    } else if is_memory_node(node) && pname == "reg" {
                        let ac = info.address_cells as usize;
                        let sc = info.size_cells as usize;
                        if ac <= 2 && sc <= 2 && prop.len() >= (ac + sc) * 4 {
                            info.memory_base = read_cells(prop, 0, ac);
                            info.memory_size = read_cells(prop, ac, sc);
                            found_memory = true;
                        }
                    } else if eq(node, b"chosen") && pname == "boot-hartid" {
                        info.chosen_boot_hart = prop_u32(prop).map(|v| v as u64);
                    } else if eq(node, b"chosen") && pname == "linux,initrd-start" {
                        initrd_start = prop_to_u64(prop);
                    } else if eq(node, b"chosen") && pname == "linux,initrd-end" {
                        initrd_end = prop_to_u64(prop);
                    }
                } else if depth == 3 && eq(names[1], b"reserved-memory") && pname == "reg" {
                    let ac = info.address_cells as usize;
                    let sc = info.size_cells as usize;
                    let entry_bytes = (ac + sc) * 4;
                    if ac <= 2 && sc <= 2 && entry_bytes > 0 {
                        let entries = prop.len() / entry_bytes;
                        for idx in 0..entries {
                            if info.reserved_count >= info.reserved.len() {
                                break;
                            }
                            let off = idx * entry_bytes;
                            let base = read_cells(prop, off / 4, ac);
                            let size = read_cells(prop, off / 4 + ac, sc);
                            if size != 0 {
                                info.reserved[info.reserved_count] = (base, size);
                                info.reserved_count += 1;
                            }
                        }
                    }
                }
            }
            4 => {}
            9 => break,
            _ => return Err(FdtError::BadStructure),
        }
    }
    if !found_memory {
        return Err(FdtError::MissingMemory);
    }
    if let (Some(start), Some(end)) = (initrd_start, initrd_end) {
        if end > start {
            info.initrd = Some((start, end));
        }
    }
    Ok(info)
}

fn align4(n: usize) -> usize {
    (n + 3) & !3
}

fn be_u32(data: &[u8], off: usize) -> Option<u32> {
    let bytes = data.get(off..off + 4)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn prop_u32(prop: &[u8]) -> Option<u32> {
    be_u32(prop, 0)
}

fn prop_to_u64(prop: &[u8]) -> Option<u64> {
    if prop.is_empty() || prop.len() > 8 {
        return None;
    }
    let mut value = 0u64;
    for &b in prop {
        value = (value << 8) | b as u64;
    }
    Some(value)
}

fn read_cells(prop: &[u8], start: usize, cells: usize) -> u64 {
    let mut value = 0u64;
    for i in 0..cells {
        value = (value << 32) | be_u32(prop, (start + i) * 4).unwrap_or(0) as u64;
    }
    value
}

fn cstr_at<'a>(data: &'a [u8], start: usize, end: usize) -> Option<(&'a [u8], usize)> {
    let slice = data.get(start..end)?;
    let len = slice.iter().position(|&b| b == 0)?;
    Some((&slice[..len], start + len + 1))
}

fn str_at<'a>(data: &'a [u8], strings_off: usize, end: usize, nameoff: usize) -> Option<&'a str> {
    let start = strings_off.checked_add(nameoff)?;
    if start >= end {
        return None;
    }
    let (bytes, _) = cstr_at(data, start, end)?;
    core::str::from_utf8(bytes).ok()
}

fn eq(node: &[u8], name: &[u8]) -> bool {
    node == name
}

fn is_memory_node(node: &[u8]) -> bool {
    node == b"memory" || node.starts_with(b"memory@")
}
