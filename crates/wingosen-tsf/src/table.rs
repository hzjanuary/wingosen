//! The installed Đoán dấu files. The table is mapped, not read: every app on
//! the system then shares one copy of its 12 MB instead of holding its own.

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Arc;

use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE};
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_READ_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandle,
    GetFileSizeEx, OPEN_EXISTING,
};
use windows::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READONLY,
    UnmapViewOfFile,
};
use windows_core::HSTRING;

use wingosen_typing::{SharedTable, StoreFiles};

/// A read-only view of a whole file and the handle that keeps writers out.
/// The store that reads it lives as long as the process; a view the store
/// refused is released.
struct View {
    ptr: *const u8,
    len: usize,
    file: HANDLE,
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.ptr as *mut c_void });
            let _ = CloseHandle(self.file);
        }
    }
}

// The view is read-only and stays mapped while anyone holds it, so any thread may read it.
unsafe impl Send for View {}
unsafe impl Sync for View {}

impl AsRef<[u8]> for View {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: ptr points at `len` mapped bytes that stay mapped and unchanged while the view
        // lives: its file stays open without write sharing, so no one can change it.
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
    // A slice cannot be longer than isize::MAX, which a 32-bit process could map.
    if size <= 0 || size as u64 > isize::MAX as u64 {
        return Err(windows_core::Error::from_hresult(windows_core::HRESULT(0x8007_000Du32 as i32)));
    }
    let mapping = unsafe { CreateFileMappingW(file, None, PAGE_READONLY, 0, 0, None)? };
    let view: MEMORY_MAPPED_VIEW_ADDRESS = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0) };
    // The view keeps the mapping alive.
    let _ = unsafe { CloseHandle(mapping) };
    if view.Value.is_null() {
        return Err(windows_core::Error::from_thread());
    }
    Ok(View { ptr: view.Value as *const u8, len: size as usize, file })
}

/// Volume and file index: the same for every name of one file, different
/// once the installer has put a new file at the path.
fn file_id(file: HANDLE) -> Option<(u32, u32, u32)> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(file, &mut info) }.ok()?;
    Some((info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow))
}

/// Whether `path` still names the file `view` maps.
fn still_at(view: &View, path: &std::path::Path) -> bool {
    let name = HSTRING::from(path.as_os_str());
    let Ok(file) = (unsafe {
        CreateFileW(
            &name,
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }) else {
        return false;
    };
    let now = file_id(file);
    let _ = unsafe { CloseHandle(file) };
    now.is_some() && now == file_id(view.file)
}

/// The table mapped, the names list read, and where learning goes. The
/// installer swaps the table last, so names read while the mapped table is
/// still the installed one belong to the same release; otherwise the open
/// fails and is tried again later.
pub fn store_files() -> Result<StoreFiles, String> {
    let dir = install_dir().ok_or("no Program Files folder")?;
    let table_path = dir.join("diacritics.timsen");
    let view = map(&table_path)?;
    let names = dir.join("diacritics.names");
    let extras = std::fs::read(&names).map_err(|e| format!("cannot read {}: {e}", names.display()))?;
    if !still_at(&view, &table_path) {
        return Err("the installer replaced the table while it was opening".into());
    }
    let learned = crate::config::learned_diacritics_file().ok_or("no LOCALAPPDATA")?;
    let table: SharedTable = Arc::new(view);
    Ok(StoreFiles { table, extras, learned })
}
