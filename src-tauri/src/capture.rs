//! The item text for a price check: one clipboard read per key press, after one Ctrl+C sent
//! to the game when the player allows it (ADR 0007).
//!
//! With **Copy the item for me** on and Path of Exile 2 as the foreground window, the
//! price-check hotkey sends exactly one Ctrl+C (key down/up, in one `SendInput` call) so the
//! game copies the hovered item, waits up to [`COPY_TIMEOUT`] for the clipboard to change and
//! then reads it once. Nothing else is ever sent: no other key, no repetition, no click, no
//! cursor movement, and nothing outside a manual key press. Otherwise (setting off, game not
//! in front, or not Windows) the hotkey only reads the clipboard once, as before.
//!
//! The key events of that Ctrl+C come from `hotkey::press::chord`, shared with the opt-in
//! vendor search hotkey (`vendor_hotkey.rs`), which sends Ctrl+F, Ctrl+A and Ctrl+V the same
//! way.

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

/// The one guard for everything that sends input to the game or touches the clipboard on a
/// key press: the price check's Ctrl+C and read, and the vendor search press
/// (`vendor_hotkey.rs`). Whichever starts second is dropped, so two never overlap.
pub static INPUT: hotkey::press::Busy = hotkey::press::Busy::new();

/// Which window is in front. A trait so the decision "why was the press empty" is tested
/// without a desktop; the real one asks Windows.
pub trait Foreground {
    fn game_in_front(&self) -> bool;
}

/// The real foreground window.
pub struct SystemForeground;

impl Foreground for SystemForeground {
    fn game_in_front(&self) -> bool {
        game_is_foreground()
    }
}

/// Why a press produced no item, asked of `fg`.
pub fn empty_cause(fg: &dyn Foreground, copy_item: bool) -> domain::capture::EmptyCause {
    domain::capture::why_empty(copy_item, fg.game_in_front())
}

/// The clipboard text for one price-check key press, after one Ctrl+C to the game when
/// `copy_item` is on and the game is in front. `None` when another press that uses the
/// clipboard or the keyboard is still running. Blocks up to [`COPY_TIMEOUT`]: call it off
/// the main thread.
pub fn item_text(app: &AppHandle, copy_item: bool) -> Option<String> {
    let Ok(_busy) = INPUT.try_acquire(std::time::Instant::now(), Duration::ZERO) else {
        log::debug!("price check pressed while another key press is running; ignored");
        return None;
    };
    let copied = copy_item && copy_from_game();
    COPIED.store(copied, Ordering::SeqCst);
    // Exactly one clipboard read per key press.
    Some(app.clipboard().read_text().unwrap_or_default())
}

/// The last price-check press really copied from the game (its Ctrl+C changed the
/// clipboard). False when the text read was left over from before (nothing under the cursor,
/// the copy off, the game not in front), so it proves nothing about where the cursor is.
static COPIED: AtomicBool = AtomicBool::new(false);

/// Whether the last [`item_text`] press copied fresh text from the game. Presses run one at
/// a time (`INPUT`), so this is the press being handled.
pub fn last_press_copied() -> bool {
    COPIED.load(Ordering::SeqCst)
}

/// Sends one Ctrl+C to Path of Exile 2 if it is the foreground window, and waits for the
/// clipboard to change; true when it changed. Without a change (nothing under the cursor, or
/// the game ignored the input) the clipboard is read as it is, as in the two-key flow.
#[cfg(windows)]
fn copy_from_game() -> bool {
    if !win::game_is_foreground() {
        log::debug!("Path of Exile 2 is not the foreground window; reading the clipboard only");
        return false;
    }
    let before = win::clipboard_sequence();
    if let Err(e) = win::send_chord(b'C') {
        log::warn!("could not send Ctrl+C to the game: {e}");
        return false;
    }
    let start = std::time::Instant::now();
    while win::clipboard_sequence() == before {
        if start.elapsed() >= COPY_TIMEOUT {
            log::debug!("the clipboard did not change after Ctrl+C; reading it as it is");
            return false;
        }
        std::thread::sleep(COPY_POLL);
    }
    true
}

/// Only Windows can send the copy: elsewhere the hotkey reads the clipboard only.
#[cfg(not(windows))]
fn copy_from_game() -> bool {
    false
}

/// Changes whenever anything writes the clipboard (not its content); 0 outside Windows.
pub fn clipboard_sequence() -> u32 {
    #[cfg(windows)]
    {
        win::clipboard_sequence()
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// Path of Exile 2 is the foreground window (never true outside Windows).
pub fn game_is_foreground() -> bool {
    #[cfg(windows)]
    {
        win::game_is_foreground()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// One `Ctrl+<letter>` to the game, as one batch (`hotkey::press::chord`). Windows only.
pub fn send_chord(letter: u8) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        win::send_chord(letter)
    }
    #[cfg(not(windows))]
    {
        let _ = letter;
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

/// The game window's title (Exiled Exchange 2 matches the same one). Path of Exile 1 is
/// "Path of Exile" and browsers append their own name.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) const GAME_TITLE: &str = "Path of Exile 2";
/// Window class of the Path of Exile clients (the one PoE 1 tools match). Confirm in game
/// for Path of Exile 2; the executable name below also identifies it.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) const GAME_CLASS: &str = "POEWindowClass";
/// The client executables start with this (`PathOfExile.exe`, `PathOfExile_x64.exe`,
/// `PathOfExileSteam.exe`), compared without case.
#[cfg_attr(not(windows), allow(dead_code))]
const GAME_EXE_PREFIX: &str = "pathofexile";

/// The window is the Path of Exile 2 client: exact title, and its class or its executable
/// name is the game's. A title alone is not enough: an Explorer folder named "Path of Exile
/// 2" has that title, but neither the class nor the executable.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn is_game_window(title: &str, class: &str, exe: &str) -> bool {
    let exe = exe.to_ascii_lowercase();
    title == GAME_TITLE
        && (class == GAME_CLASS || (exe.starts_with(GAME_EXE_PREFIX) && exe.ends_with(".exe")))
}

#[cfg(windows)]
pub(crate) mod win {
    use hotkey::press::{Held, Vk, chord};
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_CONTROL,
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

    pub fn utf16(buf: &[u16], len: i32) -> String {
        let len = usize::try_from(len).unwrap_or(0).min(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    /// File name of the executable that owns `hwnd` (`PathOfExileSteam.exe`), if readable.
    pub fn exe_name(hwnd: windows_sys::Win32::Foundation::HWND) -> Option<String> {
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

    fn vk(key: Vk) -> VIRTUAL_KEY {
        match key {
            Vk::Ctrl => VK_CONTROL,
            Vk::LeftShift => VK_LSHIFT,
            Vk::RightShift => VK_RSHIFT,
            Vk::LeftAlt => VK_LMENU,
            Vk::RightAlt => VK_RMENU,
            // The virtual-key code of a capital letter is its ASCII value.
            Vk::Letter(letter) => VIRTUAL_KEY::from(letter),
        }
    }

    /// One Ctrl+`letter`, as a single `SendInput` batch so no other input lands in the
    /// middle. Which keys go down and up, given what the player still holds from the
    /// hotkey, is `hotkey::press::chord`.
    pub fn send_chord(letter: u8) -> std::io::Result<()> {
        let held = Held {
            ctrl: is_down(VK_CONTROL),
            left_shift: is_down(VK_LSHIFT),
            right_shift: is_down(VK_RSHIFT),
            left_alt: is_down(VK_LMENU),
            right_alt: is_down(VK_RMENU),
        };
        let inputs: Vec<INPUT> = chord(letter, held)
            .into_iter()
            .map(|e| key(vk(e.key), e.up))
            .collect();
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

    struct Fake(bool);
    impl Foreground for Fake {
        fn game_in_front(&self) -> bool {
            self.0
        }
    }

    #[test]
    fn the_cause_of_an_empty_press_follows_the_foreground_window() {
        use domain::capture::EmptyCause::*;
        assert_eq!(empty_cause(&Fake(false), true), GameNotInFront);
        assert_eq!(empty_cause(&Fake(true), true), NoItem);
        assert_eq!(empty_cause(&Fake(false), false), NoItem);
    }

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
