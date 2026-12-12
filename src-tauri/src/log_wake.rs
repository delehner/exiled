//! Wakes the game log watcher when the log's folder changes (change `character-profiles`),
//! so a new `Client.txt` line reaches the app at once instead of at the next poll.
//!
//! Windows: a directory change notification (`FindFirstChangeNotificationW`, size and
//! last-write changes) on the folder of `Client.txt`. It only tells that something in the
//! folder changed: the watcher then reads the file read-only, from its last offset, as on
//! every poll. NTFS may report the size of a file another process keeps open late, so the
//! wait never lasts longer than `log_watcher::FALLBACK_POLL`. Elsewhere (and when the
//! notification cannot be set up) the watcher just polls at that interval.

use std::path::Path;

/// The waiter for the watcher of `path`.
pub fn waiter(path: &Path) -> Box<dyn log_watcher::Waiter> {
    #[cfg(windows)]
    if let Some(w) = windows::FolderChange::new(path) {
        return Box::new(w);
    }
    #[cfg(not(windows))]
    let _ = path;
    Box::new(log_watcher::Sleep)
}

#[cfg(windows)]
mod windows {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FindCloseChangeNotification,
        FindFirstChangeNotificationW, FindNextChangeNotification,
    };
    use windows_sys::Win32::System::Threading::WaitForSingleObject;

    /// A change notification handle on the log's folder (not its subfolders).
    pub struct FolderChange(HANDLE);

    // The handle is only used by the watcher thread that owns it.
    unsafe impl Send for FolderChange {}

    impl FolderChange {
        pub fn new(path: &Path) -> Option<Self> {
            let dir = path.parent()?;
            let wide: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
            // SAFETY: `wide` is a NUL-terminated UTF-16 path that outlives the call.
            let handle = unsafe {
                FindFirstChangeNotificationW(
                    wide.as_ptr(),
                    0,
                    FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE,
                )
            };
            if handle == INVALID_HANDLE_VALUE || handle.is_null() {
                log::info!("game log: no folder change notice, polling");
                return None;
            }
            Some(Self(handle))
        }
    }

    impl log_watcher::Waiter for FolderChange {
        fn wait(&mut self, max: Duration) {
            let ms = u32::try_from(max.as_millis()).unwrap_or(u32::MAX);
            // SAFETY: the handle is valid until `drop`.
            let signalled = unsafe { WaitForSingleObject(self.0, ms) } == WAIT_OBJECT_0;
            if signalled {
                // Re-arm for the next change. SAFETY: as above.
                unsafe { FindNextChangeNotification(self.0) };
            }
        }
    }

    impl Drop for FolderChange {
        fn drop(&mut self) {
            // SAFETY: the handle came from FindFirstChangeNotificationW and is closed once.
            unsafe { FindCloseChangeNotification(self.0) };
        }
    }
}
