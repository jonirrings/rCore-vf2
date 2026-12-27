//! Build an easy-fs initrd image from application and rootfs directories.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

fn w32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn collect(dir: &PathBuf, strip_elf: bool, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("read {}: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let mut name = entry.file_name().to_string_lossy().into_owned();
        if strip_elf {
            if !name.ends_with(".elf") {
                continue;
            }
            name.truncate(name.len() - 4);
        }
        let data = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        out.push((name, data));
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: easy-fs-fuse <output.img> <apps_dir> [rootfs_dir]");
        process::exit(2);
    }
    let output = PathBuf::from(&args[0]);
    let apps = PathBuf::from(&args[1]);
    let rootfs = args.get(2).map(PathBuf::from);
    let mut files = Vec::new();
    collect(&apps, true, &mut files).unwrap_or_else(|e| panic!("{e}"));
    if let Some(dir) = rootfs {
        collect(&dir, false, &mut files).unwrap_or_else(|e| panic!("{e}"));
    }
    if files.len() > easy_fs::MAX_FILES {
        panic!("too many files: {} > {}", files.len(), easy_fs::MAX_FILES);
    }
    let mut next_block = easy_fs::DATA_START_BLOCK;
    let mut layout = Vec::new();
    for (name, data) in &files {
        let name_bytes = name.as_bytes();
        if name_bytes.len() >= easy_fs::NAME_LEN {
            panic!("file name too long: {name}");
        }
        let blocks = ((data.len() + easy_fs::BLOCK_SIZE - 1) / easy_fs::BLOCK_SIZE).max(1);
        layout.push((name.clone(), data.clone(), next_block, blocks));
        next_block += blocks;
    }
    let total_blocks = next_block;
    let mut image = vec![0u8; total_blocks * easy_fs::BLOCK_SIZE];
    // Superblock.
    w32(&mut image, 0, easy_fs::MAGIC);
    w32(&mut image, 4, easy_fs::VERSION);
    w32(&mut image, 8, easy_fs::BLOCK_SIZE as u32);
    w32(&mut image, 12, total_blocks as u32);
    w32(&mut image, 16, layout.len() as u32);
    // Directory entries.
    for (i, (name, data, first_block, blocks)) in layout.iter().enumerate() {
        let off = easy_fs::DIR_START_BLOCK * easy_fs::BLOCK_SIZE + i * easy_fs::ENTRY_SIZE;
        let nb = name.as_bytes();
        image[off..off + nb.len()].copy_from_slice(nb);
        w32(&mut image, off + 32, *first_block as u32);
        w32(&mut image, off + 36, *blocks as u32);
        w32(&mut image, off + 40, data.len() as u32);
    }
    // File data.
    for (_name, data, first_block, _blocks) in &layout {
        let off = *first_block * easy_fs::BLOCK_SIZE;
        image[off..off + data.len()].copy_from_slice(data);
    }
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).ok();
    }
    fs::write(&output, &image).unwrap_or_else(|e| panic!("write {}: {e}", output.display()));
    println!(
        "[easy-fs-fuse] {}: {} files, {} blocks, {} bytes",
        output.display(),
        layout.len(),
        total_blocks,
        image.len()
    );
}
