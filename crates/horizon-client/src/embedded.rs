//! A single-file FlowMC: the prepared resources appended to the executable and unpacked once.
//!
//! The packager writes `FlowMC.exe`/`FlowMC` and then the resources' zip, then a 24-byte trailer:
//! the magic below, the zip's offset and its length. On a start with no `--resources` beside the
//! executable, [`resources`] finds that payload, unpacks it into the game's own folder once, and
//! hands the game the folder it just wrote.
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// `FMCZIP01`, then the payload's offset and length, little endian: 24 bytes at the end.
const MAGIC: &[u8; 8] = b"FMCZIP01";
const TRAILER: u64 = 24;

/// The resources packed into this executable, unpacked to `<game home>/minecraft-<version>`.
pub fn resources() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let (offset, size) = payload(&exe)?;
    let root = crate::logging::game_home().join(format!("minecraft-{}", horizon_core::VANILLA_VERSION));
    // Unpacked already: the marker the preparation itself writes.
    if root.join("horizon-resources.json").exists() {
        return Some(root);
    }
    let parent = root.parent()?;
    std::fs::create_dir_all(parent).ok()?;
    log::info!(
        "FlowMC: unpacking {} bytes of game files into {}",
        size,
        root.display()
    );
    let part = parent.join("minecraft.part.zip");
    {
        let mut source = std::fs::File::open(&exe).ok()?;
        source.seek(SeekFrom::Start(offset)).ok()?;
        let mut window = source.take(size);
        let mut out = std::fs::File::create(&part).ok()?;
        std::io::copy(&mut window, &mut out).ok()?;
    }
    let file = std::fs::File::open(&part).ok()?;
    let mut zip = zip::ZipArchive::new(file).ok()?;
    for i in 0..zip.len() {
        let Ok(mut entry) = zip.by_index(i) else {
            continue;
        };
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let dest = root.join(relative);
        if entry.is_dir() {
            let _ = std::fs::create_dir_all(&dest);
            continue;
        }
        if let Some(dir) = dest.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(mut out) = std::fs::File::create(&dest) {
            let _ = std::io::copy(&mut entry, &mut out);
        }
    }
    let _ = std::fs::remove_file(&part);
    Some(root)
}

/// The payload's `(offset, length)` when this executable carries one.
fn payload(exe: &Path) -> Option<(u64, u64)> {
    let mut file = std::fs::File::open(exe).ok()?;
    if file.metadata().ok()?.len() < TRAILER {
        return None;
    }
    file.seek(SeekFrom::End(-(TRAILER as i64))).ok()?;
    let mut trailer = [0u8; 24];
    file.read_exact(&mut trailer).ok()?;
    if &trailer[..8] != MAGIC {
        return None;
    }
    let offset = u64::from_le_bytes(trailer[8..16].try_into().ok()?);
    let size = u64::from_le_bytes(trailer[16..24].try_into().ok()?);
    (size > 0).then_some((offset, size))
}
