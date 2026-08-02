use std::fmt;
use std::fs::File;
use std::path::Path;

#[derive(Debug)]
pub enum StorageError {
    Io(std::io::Error),
    Json(serde_json::Error),
    InvalidMarker,
    AppPathUnavailable,
    NoReplaceUnsupported,
    Injected,
}

impl StorageError {
    pub fn injected() -> Self {
        Self::Injected
    }
    pub fn app_path_unavailable() -> Self {
        Self::AppPathUnavailable
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "storage I/O failure: {error}"),
            Self::Json(error) => write!(formatter, "storage JSON failure: {error}"),
            Self::InvalidMarker => formatter.write_str("invalid active generation marker"),
            Self::AppPathUnavailable => formatter.write_str("app local data path unavailable"),
            Self::NoReplaceUnsupported => {
                formatter.write_str("platform cannot safely publish without replacement")
            }
            Self::Injected => formatter.write_str("injected storage failure"),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for StorageError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

pub trait DurableFs: Send + Sync {
    fn flush_file(&self, file: &File) -> Result<(), StorageError>;
    fn publish_new(&self, source: &Path, destination: &Path) -> Result<(), StorageError>;
    fn replace_atomically(&self, source: &Path, destination: &Path) -> Result<(), StorageError>;
}

#[derive(Debug, Default)]
pub struct PlatformDurableFs;

impl DurableFs for PlatformDurableFs {
    fn flush_file(&self, file: &File) -> Result<(), StorageError> {
        flush_file(file)
    }

    fn publish_new(&self, source: &Path, destination: &Path) -> Result<(), StorageError> {
        move_file(source, destination, false)
    }

    fn replace_atomically(&self, source: &Path, destination: &Path) -> Result<(), StorageError> {
        move_file(source, destination, true)
    }
}

#[cfg(windows)]
fn flush_file(file: &File) -> Result<(), StorageError> {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FlushFileBuffers(file: *mut c_void) -> i32;
    }

    // SAFETY: `file` owns a valid Windows handle for the duration of this call.
    if unsafe { FlushFileBuffers(file.as_raw_handle()) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn flush_file(file: &File) -> Result<(), StorageError> {
    file.sync_all().map_err(Into::into)
}

#[cfg(windows)]
fn move_file(source: &Path, destination: &Path, replace: bool) -> Result<(), StorageError> {
    use std::os::windows::ffi::OsStrExt;

    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(
            existing_file_name: *const u16,
            new_file_name: *const u16,
            flags: u32,
        ) -> i32;
    }
    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let source_wide = wide(source);
    let destination_wide = wide(destination);
    let flags = MOVEFILE_WRITE_THROUGH
        | if replace {
            MOVEFILE_REPLACE_EXISTING
        } else {
            0
        };
    // SAFETY: both paths are NUL-terminated UTF-16 strings valid for this synchronous API call.
    if unsafe { MoveFileExW(source_wide.as_ptr(), destination_wide.as_ptr(), flags) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn move_file(source: &Path, destination: &Path, replace: bool) -> Result<(), StorageError> {
    if !replace {
        return publish_new_no_replace(source, destination);
    }
    std::fs::rename(source, destination).map_err(Into::into)
}

#[cfg(target_os = "linux")]
fn publish_new_no_replace(source: &Path, destination: &Path) -> Result<(), StorageError> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    const AT_FDCWD: i32 = -100;
    const RENAME_NOREPLACE: u32 = 1;
    unsafe extern "C" {
        fn renameat2(
            olddirfd: i32,
            oldpath: *const std::ffi::c_char,
            newdirfd: i32,
            newpath: *const std::ffi::c_char,
            flags: u32,
        ) -> i32;
    }

    let source = CString::new(source.as_os_str().as_bytes())
        .map_err(|_| StorageError::NoReplaceUnsupported)?;
    let destination = CString::new(destination.as_os_str().as_bytes())
        .map_err(|_| StorageError::NoReplaceUnsupported)?;
    // SAFETY: both paths are NUL-terminated byte strings valid for this synchronous libc call.
    if unsafe {
        renameat2(
            AT_FDCWD,
            source.as_ptr(),
            AT_FDCWD,
            destination.as_ptr(),
            RENAME_NOREPLACE,
        )
    } != 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn publish_new_no_replace(source: &Path, destination: &Path) -> Result<(), StorageError> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    const RENAME_EXCL: u32 = 0x4;
    unsafe extern "C" {
        fn renamex_np(
            from: *const std::ffi::c_char,
            to: *const std::ffi::c_char,
            flags: u32,
        ) -> i32;
    }

    let source = CString::new(source.as_os_str().as_bytes())
        .map_err(|_| StorageError::NoReplaceUnsupported)?;
    let destination = CString::new(destination.as_os_str().as_bytes())
        .map_err(|_| StorageError::NoReplaceUnsupported)?;
    // SAFETY: both paths are NUL-terminated byte strings valid for this synchronous libc call.
    if unsafe { renamex_np(source.as_ptr(), destination.as_ptr(), RENAME_EXCL) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(all(not(windows), not(any(target_os = "linux", target_os = "macos"))))]
fn publish_new_no_replace(_source: &Path, _destination: &Path) -> Result<(), StorageError> {
    Err(StorageError::NoReplaceUnsupported)
}
