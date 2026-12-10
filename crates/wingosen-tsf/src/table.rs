//! The installed Đoán dấu files. The table is mapped, not read: every app on
//! the system then shares one copy of its 12 MB instead of holding its own.

use std::path::PathBuf;
use std::sync::Arc;

use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ, GetFileSizeEx,
    OPEN_EXISTING,
};
use windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READONLY,
};
use windows_core::HSTRING;

use wingosen_typing::{SharedTable, StoreFiles};

/// A read-only view of a whole file, kept for the life of the process: the
/// store that reads it is never dropped.
struct View {
    ptr: *const u8,
    len: usize,
}

// The view is read-only and never unmapped, so any thread may read it.
unsafe impl Send for View {}
unsafe impl Sync for View {}

impl AsRef<[u8]> for View {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: ptr points at `len` mapped bytes that stay mapped and unchanged: the file stays
        // open without write sharing for the life of the process, so no one can change it.
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
}

/// The folder the 64-bit installer copies into, the same for the x86 DLL,
/// so both map one file: in a 32-bit process ProgramFiles names the x86 folder.
fn install_dir() -> Option<PathBuf> {
    let base = std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles"))?;
    Some(PathBuf::from(base).join("NgoSen"))
}

/// Maps `path` read-only. Write sharing is refused, so the file cannot change
/// under the view; delete sharing lets the installer delete or rename it and
/// put a new one in its place while apps still map the old one.
fn map(path: &std::path::Path) -> Result<View, String> {
    let name = HSTRING::from(path.as_os_str());
    unsafe {
        let file = CreateFileW(
            &name,
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
        .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        // The handle stays open with the view: its sharing is what keeps writers out. Closing it
        // would leave only the mapping, which blocks truncating the file but not writing into it.
        let result = map_file(file);
        if result.is_err() {
            let _ = CloseHandle(file);
        }
        result.map_err(|e| format!("cannot map {}: {e}", path.display()))
    }
}

unsafe fn map_file(file: HANDLE) -> windows_core::Result<View> {
    let mut size = 0i64;
    unsafe { GetFileSizeEx(file, &mut size)? };
    if size <= 0 {
        return Err(windows_core::Error::from_hresult(windows_core::HRESULT(0x8007_000Du32 as i32)));
    }
    let mapping = unsafe { CreateFileMappingW(file, None, PAGE_READONLY, 0, 0, None)? };
    let view: MEMORY_MAPPED_VIEW_ADDRESS = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0) };
    // The view keeps the mapping alive.
    let _ = unsafe { CloseHandle(mapping) };
    if view.Value.is_null() {
        return Err(windows_core::Error::from_thread());
    }
    Ok(View { ptr: view.Value as *const u8, len: size as usize })
}

/// The table mapped, the names list read, and where learning goes.
pub fn store_files() -> Result<StoreFiles, String> {
    let dir = install_dir().ok_or("no Program Files folder")?;
    let table: SharedTable = Arc::new(map(&dir.join("diacritics.timsen"))?);
    // A missing names list only means names get no marks.
    let extras = std::fs::read(dir.join("diacritics.names")).unwrap_or_default();
    let learned = crate::config::learned_diacritics_file().ok_or("no LOCALAPPDATA")?;
    Ok(StoreFiles { table, extras, learned })
}
