//! The item text for a price check: one clipboard read per key press, after one Ctrl+C sent
//! to the game when the player allows it (ADR 0007).
//!
//! With **Copy the item for me** on and Path of Exile 2 as the foreground window, the
//! price-check hotkey sends exactly one Ctrl+C (key down/up, in one `SendInput` call) so the
//! game copies the hovered item, waits up to [`COPY_TIMEOUT`] for the clipboard to change and
//! then reads it once. Nothing else is ever sent: no other key, no repetition, no click, no
//! cursor movement, and nothing outside a manual key press. Otherwise (setting off, game not
//! in front, or not Windows) the hotkey only reads the clipboard once, as before.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;

/// How long to wait for the game to put the item on the clipboard after our Ctrl+C.
#[cfg_attr(not(windows), allow(dead_code))]
const COPY_TIMEOUT: Duration = Duration::from_millis(500);
/// How often the clipboard sequence number is checked while waiting (no clipboard read).
#[cfg_attr(not(windows), allow(dead_code))]
const COPY_POLL: Duration = Duration::from_millis(10);

/// A capture is running; a key press meanwhile is dropped, so each press is one Ctrl+C and
/// one read and two never overlap.
static BUSY: AtomicBool = AtomicBool::new(false);

struct BusyGuard;

impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// The clipboard text for one price-check key press, after one Ctrl+C to the game when
/// `copy_item` is on and the game is in front. `None` when a previous press is still being
/// captured. Blocks up to [`COPY_TIMEOUT`]: call it off the main thread.
pub fn item_text(app: &AppHandle, copy_item: bool) -> Option<String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        log::debug!("price check pressed while the previous one is still copying; ignored");
        return None;
    }
    let _busy = BusyGuard;
    if copy_item {
        copy_from_game();
    }
    // Exactly one clipboard read per key press.
    Some(app.clipboard().read_text().unwrap_or_default())
}

/// Sends one Ctrl+C to Path of Exile 2 if it is the foreground window, and waits for the
/// clipboard to change. Without a change (nothing under the cursor, or the game ignored the
/// input) the clipboard is read as it is, as in the two-key flow.
#[cfg(windows)]
fn copy_from_game() {
    if !win::game_is_foreground() {
        log::debug!("Path of Exile 2 is not the foreground window; reading the clipboard only");
        return;
    }
    let before = win::clipboard_sequence();
    if let Err(e) = win::send_ctrl_c() {
        log::warn!("could not send Ctrl+C to the game: {e}");
        return;
    }
    let start = std::time::Instant::now();
    while win::clipboard_sequence() == before {
        if start.elapsed() >= COPY_TIMEOUT {
            log::debug!("the clipboard did not change after Ctrl+C; reading it as it is");
            return;
        }
        std::thread::sleep(COPY_POLL);
    }
}

/// Only Windows can send the copy: elsewhere the hotkey reads the clipboard only.
#[cfg(not(windows))]
fn copy_from_game() {}

/// The game window's title (Exiled Exchange 2 matches the same one). Path of Exile 1 is
/// "Path of Exile" and browsers append their own name.
#[cfg_attr(not(windows), allow(dead_code))]
const GAME_TITLE: &str = "Path of Exile 2";
/// Window class of the Path of Exile clients (the one PoE 1 tools match). Confirm in game
/// for Path of Exile 2; the executable name below also identifies it.
#[cfg_attr(not(windows), allow(dead_code))]
const GAME_CLASS: &str = "POEWindowClass";
/// The client executables start with this (`PathOfExile.exe`, `PathOfExile_x64.exe`,
/// `PathOfExileSteam.exe`), compared without case.
#[cfg_attr(not(windows), allow(dead_code))]
const GAME_EXE_PREFIX: &str = "pathofexile";

/// The window is the Path of Exile 2 client: exact title, and its class or its executable
/// name is the game's. A title alone is not enough: an Explorer folder named "Path of Exile
/// 2" has that title, but neither the class nor the executable.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_game_window(title: &str, class: &str, exe: &str) -> bool {
    let exe = exe.to_ascii_lowercase();
    title == GAME_TITLE
        && (class == GAME_CLASS || (exe.starts_with(GAME_EXE_PREFIX) && exe.ends_with(".exe")))
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_C, VK_CONTROL,
        VK_LMENU, VK_LSHIFT, VK_RMENU, VK_RSHIFT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };

    use super::is_game_window;

    /// The foreground window is the Path of Exile 2 client: see [`is_game_window`].
    pub fn game_is_foreground() -> bool {
        // SAFETY: no arguments; returns a window handle or null.
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return false;
        }
        let mut title = [0u16; 64];
        // SAFETY: `title` is valid for `title.len()` UTF-16 units and the call writes at most
        // that many, the terminating NUL included.
        let len = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) };
        let title = utf16(&title, len);
        let mut class = [0u16; 64];
        // SAFETY: as above, for the class name.
        let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
        let class = utf16(&class, len);
        let exe = exe_name(hwnd).unwrap_or_default();
        let game = is_game_window(&title, &class, &exe);
        if !game && title == super::GAME_TITLE {
            log::debug!("window titled like the game but class {class:?}, exe {exe:?}: not it");
        }
        game
    }

    fn utf16(buf: &[u16], len: i32) -> String {
        let len = usize::try_from(len).unwrap_or(0).min(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    /// File name of the executable that owns `hwnd` (`PathOfExileSteam.exe`), if readable.
    fn exe_name(hwnd: windows_sys::Win32::Foundation::HWND) -> Option<String> {
        let mut pid = 0u32;
        // SAFETY: `hwnd` is a window handle (possibly stale: the call then returns 0) and
        // `pid` is a valid out pointer.
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == 0 {
            return None;
        }
        // SAFETY: limited query access only; a null handle means no access.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return None;
        }
        let mut path = [0u16; 1024];
        let mut size = path.len() as u32;
        // SAFETY: `path` holds `size` UTF-16 units; on success `size` is the length written.
        let ok = unsafe {
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut size)
        };
        // SAFETY: `process` is a handle we opened and close once.
        unsafe { CloseHandle(process) };
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&path[..(size as usize).min(path.len())]);
        path.rsplit(['\\', '/']).next().map(str::to_owned)
    }

    /// Changes whenever any app writes the clipboard; reading it does not read the content.
    pub fn clipboard_sequence() -> u32 {
        // SAFETY: no arguments, no side effects.
        unsafe { GetClipboardSequenceNumber() }
    }

    fn is_down(vk: VIRTUAL_KEY) -> bool {
        // SAFETY: any virtual-key code is a valid argument; the high bit means "down".
        unsafe { GetAsyncKeyState(i32::from(vk)) < 0 }
    }

    fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        // SAFETY: plain lookup of the scan code for a virtual-key code.
        let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) };
        let mut flags = if up { KEYEVENTF_KEYUP } else { 0 };
        if vk == VK_RMENU {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: u16::try_from(scan).unwrap_or(0),
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    /// One Ctrl+C, as a single `SendInput` batch so no other input lands in the middle.
    ///
    /// - If the player is already holding Ctrl (a Ctrl+... hotkey, as EE2 skips the
    ///   modifiers already pressed): no Ctrl is injected, only the Shift/Alt releases below
    ///   and C down, C up. The player's own Ctrl stays down, untouched.
    /// - Otherwise: Ctrl down first (so releasing a held Alt does not open the window menu),
    ///   then the releases, C down, C up, Ctrl up.
    ///
    /// Every Shift or Alt the player still holds from the hotkey gets a key-up, so the game
    /// sees Ctrl+C, not Ctrl+Shift+C or Ctrl+Alt+C. Those releases are not undone on
    /// purpose (that would be more input): until the player lets go of the key physically,
    /// Windows and the game think it is up.
    pub fn send_ctrl_c() -> std::io::Result<()> {
        let held_ctrl = is_down(VK_CONTROL);
        let mut inputs = Vec::with_capacity(8);
        if !held_ctrl {
            inputs.push(key(VK_CONTROL, false));
        }
        for vk in [VK_LSHIFT, VK_RSHIFT, VK_LMENU, VK_RMENU] {
            if is_down(vk) {
                inputs.push(key(vk, true));
            }
        }
        inputs.extend([key(VK_C, false), key(VK_C, true)]);
        if !held_ctrl {
            inputs.push(key(VK_CONTROL, true));
        }
        // SAFETY: `inputs` is a valid slice of initialized `INPUT`s and `cbsize` is the size
        // of one `INPUT`, as the API requires.
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            )
        };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            // Partly sent: blocked by UIPI (the game runs as administrator) or another app.
            Err(std::io::Error::last_os_error())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_game_client_counts_as_the_game_window() {
        let title = "Path of Exile 2";
        assert!(is_game_window(
            title,
            "POEWindowClass",
            "PathOfExileSteam.exe"
        ));
        assert!(is_game_window(
            title,
            "SomethingElse",
            "PathOfExile_x64.exe"
        ));
        assert!(is_game_window(title, "POEWindowClass", ""));
        // An Explorer folder or a shortcut named like the game.
        assert!(!is_game_window(title, "CabinetWClass", "explorer.exe"));
        assert!(!is_game_window(title, "Chrome_WidgetWin_1", "chrome.exe"));
        // Path of Exile 1, or a browser tab.
        assert!(!is_game_window(
            "Path of Exile",
            "POEWindowClass",
            "PathOfExile.exe"
        ));
        assert!(!is_game_window(
            "Path of Exile 2 - Google Chrome",
            "Chrome_WidgetWin_1",
            "chrome.exe"
        ));
    }
}
