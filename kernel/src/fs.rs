//! Simple in-memory filesystem for the boot ramdisk.
//! Layout on disk (after kernel.bin): a directory block followed by file records.
//!
//!   [DirHeader][FileRecord...][file data...]
//!
//! FileRecord:
//!   name [u8; 32] (null padded)
//!   offset: u32  (bytes from start of ramdisk image)
//!   size:   u32

use core::str::from_utf8;

pub const MAX_FILES: usize = 32;

#[repr(C, packed)]
pub struct FileRecord {
    pub name: [u8; 32],
    pub offset: u32,
    pub size: u32,
}

#[repr(C, packed)]
pub struct DirHeader {
    pub magic: [u8; 4],   // b"RUFS"
    pub count: u32,
}

pub struct FileSystem {
    base: *const u8,
    records: &'static [FileRecord],
}

impl FileSystem {
    /// Create a filesystem view over a ramdisk image located at `base` in memory.
    pub unsafe fn new(base: *const u8) -> Option<Self> {
        let header = &*(base as *const DirHeader);
        if header.magic != *b"RUFS" {
            return None;
        }
        let count = header.count as usize;
        if count > MAX_FILES {
            return None;
        }
        let rec_slice = core::slice::from_raw_parts(
            base.add(core::mem::size_of::<DirHeader>()) as *const FileRecord,
            count,
        );
        Some(Self { base, records: rec_slice })
    }

    pub fn find(&self, name: &str) -> Option<&FileRecord> {
        self.records.iter().find(|r| {
            let n = from_utf8(&r.name).unwrap_or("");
            n.trim_end_matches('\0') == name
        })
    }

    pub fn data(&self, rec: &FileRecord) -> &'static [u8] {
        unsafe {
            core::slice::from_raw_parts(self.base.add(rec.offset as usize), rec.size as usize)
        }
    }

    pub fn list(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for r in self.records {
            if let Ok(n) = from_utf8(&r.name) {
                out.push(n.trim_end_matches('\0'));
            }
        }
        out
    }
}

/// Global filesystem pointer, populated by the boot loader / kernel init.
pub static mut FILESYSTEM: Option<FileSystem> = None;

pub fn init(base: *const u8) {
    unsafe {
        FILESYSTEM = FileSystem::new(base);
    }
}

pub fn read_file(name: &str) -> Option<&'static [u8]> {
    unsafe {
        FILESYSTEM.as_ref()?.find(name).map(|r| FILESYSTEM.as_ref().unwrap().data(r))
    }
}
