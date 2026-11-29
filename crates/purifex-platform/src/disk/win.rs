//! The calls to Windows of the disk walk: the entries of a folder with their size on
//! disk and file id (without opening the files), the size of one file, and a volume.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, ERROR_NO_MORE_FILES, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FileIdBothDirectoryInfo, GetCompressedFileSizeW, GetDiskFreeSpaceExW,
    GetFileInformationByHandleEx, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_LIST_DIRECTORY, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

/// Offsets inside `FILE_ID_BOTH_DIR_INFO`.
const NEXT: usize = 0;
const END_OF_FILE: usize = 40;
const ALLOCATION: usize = 48;
const ATTRIBUTES: usize = 56;
const NAME_LENGTH: usize = 60;
/// Holds the reparse tag when the entry is a reparse point.
const EA_SIZE: usize = 64;
const FILE_ID: usize = 96;
const NAME: usize = 104;

/// One entry of a folder, as the folder itself describes it.
pub struct Entry {
    pub name: Vec<u16>,
    pub logical: u64,
    pub allocated: u64,
    pub attributes: u32,
    pub reparse_tag: u32,
    pub id: u64,
}

struct Folder(HANDLE);

impl Drop for Folder {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateFileW and is closed only here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// `C:\x` as `\\?\C:\x`, so paths over 260 characters work.
fn verbatim(path: &Path) -> Vec<u16> {
    let text = path.as_os_str();
    let mut wide: Vec<u16> = Vec::new();
    if !text.to_string_lossy().starts_with(r"\\") {
        wide.extend(r"\\?\".encode_utf16());
    }
    wide.extend(text.encode_wide());
    wide.push(0);
    wide
}

fn open(path: &Path) -> Result<Folder, String> {
    let wide = verbatim(path);
    // SAFETY: `wide` ends in a zero and outlives the call.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )
    };
    handle.map(Folder).map_err(|e| e.message())
}

/// Reads a whole folder; `buffer` is reused between folders.
pub fn entries(path: &Path, buffer: &mut [u64], out: &mut Vec<Entry>) -> Result<(), String> {
    let folder = open(path)?;
    let bytes = std::mem::size_of_val(buffer);
    loop {
        // SAFETY: `buffer` is writable, 8-byte aligned and `bytes` long.
        let read = unsafe {
            GetFileInformationByHandleEx(
                folder.0,
                FileIdBothDirectoryInfo,
                buffer.as_mut_ptr().cast::<c_void>(),
                bytes as u32,
            )
        };
        match read {
            Ok(()) => {
                // SAFETY: the same memory seen as bytes, `bytes` long.
                let raw = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast(), bytes) };
                parse(raw, out);
            }
            Err(e) if e.code() == ERROR_NO_MORE_FILES.to_hresult() => return Ok(()),
            Err(e) => return Err(e.message()),
        }
    }
}

fn number<const N: usize>(raw: &[u8], at: usize) -> Option<[u8; N]> {
    raw.get(at..at + N)?.try_into().ok()
}

fn entry_at(raw: &[u8]) -> Option<Entry> {
    let long = |at| number::<8>(raw, at).map(u64::from_le_bytes);
    let short = |at| number::<4>(raw, at).map(u32::from_le_bytes);
    let length = short(NAME_LENGTH)? as usize;
    let name = raw.get(NAME..NAME + length)?;
    let attributes = short(ATTRIBUTES)?;
    Some(Entry {
        name: name
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect(),
        logical: long(END_OF_FILE)?,
        allocated: long(ALLOCATION)?,
        attributes,
        reparse_tag: if attributes & 0x400 != 0 {
            short(EA_SIZE)?
        } else {
            0
        },
        id: long(FILE_ID)?,
    })
}

/// The chained entries of one answer, without `.` and `..`.
fn parse(mut raw: &[u8], out: &mut Vec<Entry>) {
    const DOT: u16 = b'.' as u16;
    while let Some(entry) = entry_at(raw) {
        if entry.name != [DOT] && entry.name != [DOT, DOT] {
            out.push(entry);
        }
        let next = number::<4>(raw, NEXT).map_or(0, u32::from_le_bytes) as usize;
        match raw.get(next..) {
            Some(rest) if next > 0 => raw = rest,
            _ => break,
        }
    }
}

/// What Windows says the file takes on disk, asked file by file.
pub fn size_on_disk(path: &Path) -> Option<u64> {
    let wide = verbatim(path);
    let mut high = 0u32;
    // SAFETY: `wide` ends in a zero and `high` outlives the call.
    let low = unsafe { GetCompressedFileSizeW(PCWSTR(wide.as_ptr()), Some(&mut high)) };
    (low != u32::MAX).then_some(u64::from(high) << 32 | u64::from(low))
}

/// Size and free room of the volume that holds `path`.
pub fn volume_space(path: &Path) -> Result<(u64, u64), String> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let (mut total, mut free) = (0u64, 0u64);
    // SAFETY: `wide` ends in a zero; `total` and `free` outlive the call.
    unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(wide.as_ptr()),
            None,
            Some(&mut total),
            Some(&mut free),
        )
    }
    .map_err(|e| e.message())?;
    Ok((total, free))
}
