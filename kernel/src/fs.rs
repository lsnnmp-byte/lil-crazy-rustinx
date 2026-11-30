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
    /// The ramdisk lives for the entire kernel runtime, so all borrows are 'static.
    pub unsafe fn new(base: *const u8, count_max: usize) -> Option<Self> {
        let header = &*(base as *const DirHeader);
        if header.magic != *b"RUFS" {
            return None;
        }
        let count = header.count as usize;
        if count > count_max {
            return None;
        }
        let rec_slice: &'static [FileRecord] =
            core::slice::from_raw_parts(base.add(core::mem::size_of::<DirHeader>()) as *const FileRecord, count);
        Some(Self { base, records: rec_slice })
    }

    pub fn find(&self, name: &str) -> Option<&FileRecord> {
        self.records.iter().find(|r| {
            let n = from_utf8(&r.name).unwrap_or("");
            n.trim_end_matches('\0') == name
        })
    }

    pub fn data(&self, rec: &FileRecord) -> &'static [u8] {
        unsafe { core::slice::from_raw_parts(self.base.add(rec.offset as usize), rec.size as usize) }
    }

    /// List all file names in the filesystem.
    pub fn list_names(&self) -> &'static [&'static str] {
        // Build a static list of file name references.
        // Names live inside the records (which are 'static), so we can return
        // references to their trimmed content.
        unsafe {
            static mut NAMES: [&'static str; MAX_FILES] = [""; MAX_FILES];
            let count = self.records.len().min(MAX_FILES);
            for i in 0..count {
                let n = from_utf8(&self.records[i].name).unwrap_or("");
                NAMES[i] = n.trim_end_matches('\0');
            }
            &NAMES[..count]
        }
    }
}

/// Global filesystem pointer, populated by the boot loader / kernel init.
pub static mut FILESYSTEM: Option<FileSystem> = None;

pub fn init(base: *const u8) {
    unsafe {
        FILESYSTEM = FileSystem::new(base, MAX_FILES);
    }
}

pub fn read_file(name: &str) -> Option<&'static [u8]> {
    unsafe {
        let fs = FILESYSTEM.as_ref()?;
        let rec = fs.find(name)?;
        Some(fs.data(rec))
    }
}

/// List all file names in the filesystem.
pub fn list_files() -> Option<&'static [&'static str]> {
    unsafe { FILESYSTEM.as_ref().map(|fs| fs.list_names()) }
}
