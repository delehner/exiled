//! Inventory icons (changes `mini-hud`, part C, and `inventory-icons-follow-panel`): the
//! items the player pressed the Select item hotkey on, remembered at their inventory cell or
//! equipment slot, and shown back as the mini HUD's arrow and a short price on those places
//! while the inventory panel is believed open.
//!
//! An F2 press on a grid cell or an equipment slot remembers the item however the
//! inventory opened (its key, the stash, a vendor), with the press's result (price or no
//! price) once it arrives; a ground label in that area is a rare bogus entry, replaced by
//! the next press there. Equipped slots without a press show the Build view's price of the
//! captured gear, when it has one.
//!
//! Whether the panel is open is `domain::inventory::Panel`: the inventory key pressed alone
//! opens or closes it (not while a chat line is typed: Enter opens and sends the chat,
//! Escape closes it), Escape and Space close it, a left click on its close button (X) or
//! off the panel closes it (change `inventory-close-x`), a zone change in the game log
//! closes it, the game leaving the foreground hides the icons (back on return), and the
//! cursor away from the panel for a few seconds hides them until it comes back. A poll
//! ([`watch_panel`], only while the hook runs and the panel is believed open) reads the
//! cursor and the foreground window for those rules, and lets only
//! the icons take clicks: a click opens that press's stored result in the overlay
//! ([`inventory_open`]), never a new search, without taking the focus from the game.
//!
//! Each decision is logged at debug level (the decision only, never the key: ADR 0012),
//! each remembered item and each showing of the icons at info level with a count; `apply`
//! names the configured key (a setting).
//!
//! Policy (CLAUDE.md, ADRs 0007, 0012 and 0013):
//! - Nothing is read from the game or the screen. A place is computed from the cursor
//!   position at the moment of the player's own F2 press, the game window's client area and
//!   the inventory layout (`domain::inventory`); the item is the one that press already
//!   copied (its one Ctrl+C). No hover, no scan, no other clipboard read. The poll reads
//!   only the cursor position and which window is in front.
//! - The inventory key (default `I`), Escape and Enter, and Space while the panel is
//!   believed open, are only observed, with a passive low-level keyboard hook that always
//!   passes every key on (`CallNextHookEx`, never a non-zero return): the game gets them
//!   untouched. None is a registered hotkey (that would take the key from the game). The
//!   hook forwards only those keys, only their first key-down (not the auto-repeat) and
//!   never injected keys, with whether a modifier was held; no other key leaves the hook
//!   procedure and none is logged or stored. It runs only while Path of Exile 2 runs and the
//!   **Inventory icons** setting is on, and a forwarded key does something only with the
//!   game in front.
//! - Left clicks are only observed too, with a passive low-level mouse hook installed only
//!   while the panel is believed open with the game in front (and removed as soon as it is
//!   not): it always passes every event on, forwards only the position of a real (not
//!   injected) left button press, and nothing else (no movement, no other button, nothing
//!   logged but the decision). A click on one of exiled's own windows is not the game's.
//! - Nothing is ever sent to the game.
//!
//! Remembered items live in memory, per league and character (the game log's, when the
//! log is on), and are forgotten when the game closes or on **Clear**.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use domain::GearTrend;
use domain::inventory::{
    self as geo, Calibration, Change, ClickSpot, EquipSlot, Grid, Panel, Place, Remembered,
    ScreenRect, Signal,
};
use item_parser::Item;
use tauri::{AppHandle, Emitter, Manager};

use crate::hud::{self, Amount, Surface};
use crate::{CheckEvent, OVERLAY, State, settings};

/// How long a calibration waits for the inventory key and then for the two clicks.
const CALIBRATION_FOR: Duration = Duration::from_secs(90);

/// How often the panel poll reads the cursor (hit test of the icons, cursor rule).
const POLL_EVERY: Duration = Duration::from_millis(50);
/// How often it reads the foreground window and the game's client area.
const FOREGROUND_EVERY: u32 = 5;
/// While the panel is open but its icons are hidden (the game in the background, the
/// cursor away), the poll only waits for them to come back, this often.
const HIDDEN_POLL_EVERY: Duration = Duration::from_millis(250);

/// What is remembered about an item.
#[derive(Clone)]
pub struct Entry {
    /// The press's check id: its arrow, price and result arrive later.
    pub id: u64,
    /// The item the press read (parsed, never the clipboard text).
    pub item: Item,
    /// The press's last check event (`priced` or `no_price`), shown again on a click.
    pub result: Option<CheckEvent>,
    pub trend: Option<GearTrend>,
    pub price: Option<Amount>,
}

type Key = (Option<String>, Option<String>);

#[derive(Default)]
pub struct Inventory {
    entries: Mutex<HashMap<Key, Vec<Remembered<Entry>>>>,
    /// The calibration is waiting for the inventory key (then for the clicks), until then.
    calibrating: Mutex<Option<Instant>>,
    /// The first click of a running calibration, and the client area it was made on.
    first_click: Mutex<Option<(ScreenRect, (i32, i32))>>,
    /// Bumped by each calibration, so an old timeout does not end a new one.
    calibration_id: AtomicU64,
    watching: AtomicBool,
    /// Held while the hook is started or stopped, so the last game start, game end or
    /// settings save always wins (`apply`).
    applying: Mutex<()>,
    /// Whether the panel is believed open ([`Panel`]). A Select item press only ever opens
    /// it (`Signal::PressOnPanel`: the item was copied from the panel).
    panel: Mutex<Panel>,
    /// The inventory key watched now (virtual-key code): a new key starts the panel over.
    key: Mutex<Option<u16>>,
    /// Bumped by each start of the panel poll, so an older poll stops.
    poll: AtomicU64,
    /// Bumped by every change of the remembered items, so the poll tries to show them
    /// again only when something changed.
    entries_gen: AtomicU64,
    /// The equipped values hotkey's "Values: on/off" drawn over the icons, until then.
    notice: Mutex<Option<(hud::Toast, Instant)>>,
    /// The (league, character) lists already filled from the saved gear in this run of the
    /// game: the saved equipment comes back once, so **Clear** stays cleared (R-INV-013).
    restored: Mutex<std::collections::HashSet<Key>>,
}

/// Bumped by every settings save and calibration change: the panel poll reads the
/// calibrations again only then, never the whole settings on each tick.
static CALIBRATION_GEN: AtomicU64 = AtomicU64::new(0);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn inventory(app: &AppHandle) -> Option<tauri::State<'_, Inventory>> {
    app.try_state::<Inventory>()
}

/// League (the pricer's) and character (the game log's, when it knows one).
fn key(state: &State) -> Key {
    let character = match state.game_log.status() {
        crate::game_log::LogStatus::Watching(s) => s.progress.character,
        _ => None,
    };
    (state.pricer.current_league(), character)
}

/// The remembered items of `key`. Once the character is known, the items remembered while it
/// was not (the log unsure, before "Which character?" was answered) are moved to it
/// (`domain::inventory::adopt`), so answering never drops the icons pressed meanwhile.
fn list_for(
    entries: &mut HashMap<Key, Vec<Remembered<Entry>>>,
    key: Key,
) -> &mut Vec<Remembered<Entry>> {
    if key.1.is_some()
        && let Some(unsure) = entries.remove(&(key.0.clone(), None))
    {
        geo::adopt(unsure, entries.entry(key.clone()).or_default());
    }
    entries.entry(key).or_default()
}

/// Same value for the same item. Stackables also by place: two stacks of the same currency
/// are two entries.
fn identity(item: &Item, place: Place) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    item.name.hash(&mut h);
    item.base_type.hash(&mut h);
    item.item_level.hash(&mut h);
    for line in item.modifiers.iter().flat_map(|m| m.lines.iter()) {
        line.text.hash(&mut h);
    }
    if item.stack_size.is_some() {
        place.hash(&mut h);
    }
    h.finish()
}

pub fn init(app: &AppHandle) {
    app.manage(Inventory::default());
}

/// Where an F2 press happened: the game's client area and the cursor, taken the moment
/// the hotkey fires, before the capture and before any exiled window shows. Taken later,
/// the overlay (shown or brought up by the press) or the badge can be in front, so the game
/// is no longer the foreground window and the press would be lost.
#[derive(Debug, Clone, Copy)]
pub struct PressSpot {
    client: ScreenRect,
    cursor: (f64, f64),
}

impl PressSpot {
    /// The cursor at the press, physical pixels.
    pub fn cursor(&self) -> (f64, f64) {
        self.cursor
    }

    /// The game's client area at the press, physical pixels.
    pub fn client(&self) -> ScreenRect {
        self.client
    }
}

/// The press's [`PressSpot`], when the game is in front: the cursor (`GetCursorPos`, read
/// only) and the game's client area. Taken whether or not the icons are on: it also tells
/// whether the item is equipped (change `gear-equipped-only`).
pub fn press_spot(app: &AppHandle) -> Option<PressSpot> {
    let Some(client) = game::client_rect() else {
        log::info!("inventory: press place unknown: the game is not in front");
        return None;
    };
    let Ok(cursor) = app.cursor_position() else {
        log::info!("inventory: press place unknown: no cursor position");
        return None;
    };
    Some(PressSpot {
        client,
        cursor: (cursor.x, cursor.y),
    })
}

/// Where the press was for saving gear (`domain::inventory::press_place`): an equipment slot
/// by the calibration of this client size, else the default layout (change
/// `f2-equipped-always-saves`); unknown without the game in front.
pub fn press_place(spot: Option<PressSpot>, calibrations: &[Calibration]) -> geo::PressPlace {
    let place = geo::press_place(spot.map(|s| s.client), spot.map(|s| s.cursor), calibrations);
    log::debug!("inventory: press place {place:?}");
    place
}

/// [`press_place`] once the press's `item` is known: a press in a gap between slots goes to
/// the nearest slot the item's class fits (`domain::inventory::press_place_for`).
pub fn press_place_for(
    spot: Option<PressSpot>,
    calibrations: &[Calibration],
    item: &Item,
) -> geo::PressPlace {
    geo::press_place_for(
        spot.map(|s| s.client),
        spot.map(|s| s.cursor),
        calibrations,
        |slot| fits(slot, item),
    )
}

/// `place` for saving gear, gated by the panel (R-INV-012, `domain::inventory::gear_place`):
/// with the panel tracked (inventory icons on), an equipped press saves only while it is
/// believed open, or when this press's own
/// Ctrl+C (`copied`) copied the item from a cell or a slot itself; otherwise it is only
/// priced, so something copyable in the game world where the closed panel would be is
/// never saved as gear.
pub fn gear_place(
    app: &AppHandle,
    spot: Option<PressSpot>,
    calibrations: &[Calibration],
    place: geo::PressPlace,
    copied: bool,
) -> geo::PressPlace {
    // Only a tracked panel can be believed closed: with the inventory icons off (no key
    // watched) exiled knows nothing of the panel, and the press saves as before.
    let open = inventory(app)
        .is_none_or(|inv| !inv.watching.load(Ordering::SeqCst) || lock(&inv.panel).is_open());
    let gated = geo::gear_place(
        place,
        spot.map(|s| s.client),
        spot.map(|s| s.cursor),
        calibrations,
        open,
        copied,
    );
    if gated != place {
        log::info!(
            "inventory: equipped press not saved as gear: the panel is not known open \
             (believed open: {open}, own copy: {copied})"
        );
    }
    gated
}

/// Whether `item` can go in equipment slot `slot` (its class).
fn fits(slot: EquipSlot, item: &Item) -> bool {
    domain::capture::slot_fits(slot.pob_name(), item.item_class.as_deref())
}

/// The F2 press `id` read `item`: remembers it at the inventory cell or equipment slot under
/// the cursor at the press (`spot`). Its arrow is computed from memory right after; its
/// price and result come with the press's price lookup ([`set_price`], [`set_result`]).
/// `copied`: this press's Ctrl+C changed the clipboard (only then does it prove the panel
/// open).
pub fn remember(
    app: &AppHandle,
    state: &Arc<State>,
    spot: Option<PressSpot>,
    item: &Item,
    id: u64,
    copied: bool,
) {
    let settings = state.settings();
    let (Some(spot), true) = (spot, settings.inventory_icons) else {
        // Not remembered: the icons still follow the new badge (an earlier badge's item
        // gets its icon back).
        redraw(app);
        return;
    };
    let Some(inv) = inventory(app) else {
        return;
    };
    let grid = geo::grid(spot.client, &settings.inventory_calibration);
    let Some(place) = grid.place_for(spot.cursor.0, spot.cursor.1, |slot| fits(slot, item)) else {
        // Where it was, relative to the client area, so a layout or calibration that does
        // not line up shows in the log.
        log::info!(
            "inventory: press not remembered: off the grid and the equipment ({:.0}, {:.0} in \
             {}x{}, {})",
            spot.cursor.0 - f64::from(spot.client.x),
            spot.cursor.1 - f64::from(spot.client.y),
            spot.client.width,
            spot.client.height,
            if settings
                .inventory_calibration
                .iter()
                .any(|c| (c.client_width, c.client_height)
                    == (spot.client.width, spot.client.height))
            {
                "calibrated"
            } else {
                "default layout"
            }
        );
        redraw(app);
        return;
    };
    let entry = Remembered {
        place,
        identity: identity(item, place),
        data: Entry {
            id,
            item: item.clone(),
            result: None,
            trend: None,
            price: None,
        },
    };
    let count = {
        let mut entries = lock(&inv.entries);
        let list = list_for(&mut entries, key(state));
        geo::remember_press(list, entry);
        list.len()
    };
    match place {
        Place::Cell(cell) => log::info!(
            "inventory: item remembered at cell ({}, {}); {count} remembered",
            cell.column,
            cell.row
        ),
        Place::Slot { slot } => log::info!(
            "inventory: item remembered at equipment slot {}; {count} remembered",
            slot.pob_name()
        ),
    }
    // The item was copied from the panel just now: it is open, even when exiled missed its
    // key or a zone line closed it after the open (change `independent-overlay-windows`).
    // Only a press whose Ctrl+C changed the clipboard counts: text left over from an earlier
    // copy says nothing about what is under the cursor.
    // Only a press on a cell or a slot itself proves it (`Grid::proves_open`, QA S1).
    let opened = inv.watching.load(Ordering::SeqCst)
        && copied
        && grid.proves_open(spot.cursor.0, spot.cursor.1)
        && lock(&inv.panel).signal(Signal::PressOnPanel, Instant::now()) == Change::Show;
    if opened {
        log::info!("inventory: panel open (an item was pressed on it)");
        inv.entries_gen.fetch_add(1, Ordering::SeqCst);
        show(app);
        watch_panel(app);
    } else {
        // Icons on the screen drop the item this press replaced; the press's own item waits
        // for its badge (one pill per item).
        redraw(app);
    }
    let (app, state, item) = (app.clone(), state.clone(), item.clone());
    tauri::async_runtime::spawn(async move {
        if let Some(v) = hud::verdict(&state, &item).await {
            update(&app, id, |e| e.trend = Some(v.trend));
        }
    });
}

fn update(app: &AppHandle, id: u64, change: impl FnOnce(&mut Entry)) {
    let Some(inv) = inventory(app) else {
        return;
    };
    let found = {
        let mut entries = lock(&inv.entries);
        entries
            .values_mut()
            .flatten()
            .find(|e| e.data.id == id)
            .map(|e| change(&mut e.data))
            .is_some()
    };
    // Icons on the screen show the new arrow or price.
    if found {
        redraw(app);
    }
}

/// Something the icons draw from changed (the remembered items, a new F2 press, the F2 badge
/// going): icons on the screen are drawn again at once, and hidden when nothing is left to
/// draw (the only item is the one under the badge); a panel poll that found nothing to draw
/// tries again.
pub fn redraw(app: &AppHandle) {
    let Some(inv) = inventory(app) else {
        return;
    };
    inv.entries_gen.fetch_add(1, Ordering::SeqCst);
    // A panel closed meanwhile: its own signal hides the icons, never drawn again here.
    if !lock(&inv.panel).shows() || !hud::shows(app, hud::Showing::Inventory) {
        return;
    }
    if draw(app) == Drawn::Nothing {
        hud::hide(app, Surface::Icons);
    }
}

/// The price of press `id` arrived (one unit).
pub fn set_price(app: &AppHandle, id: u64, price: &Amount) {
    update(app, id, |e| e.price = Some(price.clone()));
}

/// The result of press `id` arrived (`priced` or `no_price`): kept for a click on its icon.
pub fn set_result(app: &AppHandle, id: u64, event: &CheckEvent) {
    if matches!(
        event,
        CheckEvent::Priced { .. } | CheckEvent::NoPrice { .. }
    ) {
        update(app, id, |e| e.result = Some(event.clone()));
    }
}

/// Forgets the bag's items, every league and character (change `gear-equipped-only`): a bag
/// icon lives only for its own F2 result, so the next press, the result going away (the
/// badge fading, the overlay hidden) and the panel closing drop it. The equipment slots'
/// items stay.
pub fn forget_bag(app: &AppHandle) {
    if drop_bag(app) && hud::shows(app, hud::Showing::Inventory) && !show(app) {
        hud::hide(app, Surface::Icons);
    }
}

/// [`forget_bag`] without drawing: for the badge's fade, whose hide draws right after
/// ([`redraw`]), so the icons are drawn once (QA B17). `true` when a bag item was dropped.
pub fn drop_bag(app: &AppHandle) -> bool {
    let Some(inv) = inventory(app) else {
        return false;
    };
    let dropped = lock(&inv.entries)
        .values_mut()
        .fold(false, |any, list| geo::forget_bag(list) | any);
    if dropped {
        inv.entries_gen.fetch_add(1, Ordering::SeqCst);
        log::debug!("inventory: bag icons forgotten");
    }
    dropped
}

/// Forgets every remembered item (**Clear**, and when the game closes).
pub fn forget_all(app: &AppHandle) {
    if let Some(inv) = inventory(app) {
        lock(&inv.entries).clear();
        inv.entries_gen.fetch_add(1, Ordering::SeqCst);
    }
}

/// Starts or stops observing the inventory key: only while the game runs and the setting
/// is on. Called at the game's start and end and when the settings change.
///
/// Every caller (game start, game end, settings save) goes through here under one lock and
/// reads the settings and the game state inside it, after the caller changed them: two
/// calls racing can no longer leave the hook on with the setting off or the game gone.
pub fn apply(app: &AppHandle) {
    let (Some(state), Some(inv)) = (app.try_state::<Arc<State>>(), inventory(app)) else {
        return;
    };
    let _one_at_a_time = lock(&inv.applying);
    let settings = state.settings();
    // A settings save may have changed the calibrations.
    CALIBRATION_GEN.fetch_add(1, Ordering::SeqCst);
    let key = hotkey::watch::watched_key(
        settings.inventory_icons,
        crate::lifecycle::in_game(app),
        &settings.inventory_key,
    );
    inv.watching.store(key.is_some(), Ordering::SeqCst);
    match key.and_then(hotkey::watch::key_name) {
        Some(name) => log::info!("inventory icons: watching the inventory key {name}"),
        None => log::info!(
            "inventory icons: not watching ({})",
            if !settings.inventory_icons {
                "icons off"
            } else if !crate::lifecycle::in_game(app) {
                "game not running"
            } else {
                "unusable key"
            }
        ),
    }
    // Another key: what was believed of the panel came from the old key's presses, and the
    // new key's first press must not be read against it (it would invert open and closed).
    // The panel is unknown until proven: an F2 that copied an item from it (open), or Escape,
    // Space or a zone change (closed); the new key's presses alone never guess (R-INV-004).
    let previous = std::mem::replace(&mut *lock(&inv.key), key);
    if previous.is_some() && key.is_some() && previous != key {
        log::info!("inventory: the inventory key changed, the panel is unknown until proven");
        lock(&inv.panel).forget();
        inv.poll.fetch_add(1, Ordering::SeqCst);
        game::watch_clicks(false);
        forget_bag(app);
        if hud::shows(app, hud::Showing::Inventory) {
            hud::hide(app, Surface::Icons);
        }
    }
    match key {
        Some(vk) => game::watch(app, vk),
        None => {
            game::unwatch();
            lock(&inv.panel).reset();
            forget_bag(app);
            inv.poll.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// The game is gone (`lifecycle` already set it so): the hook stops through [`apply`] and
/// the session's items are forgotten.
pub fn exited(app: &AppHandle) {
    apply(app);
    forget_all(app);
    if let Some(inv) = inventory(app) {
        // The next run of the game gets the saved equipment back (R-INV-013).
        lock(&inv.restored).clear();
        *lock(&inv.calibrating) = None;
        *lock(&inv.first_click) = None;
        lock(&inv.panel).reset();
        inv.poll.fetch_add(1, Ordering::SeqCst);
    }
}

/// A key the hook forwards: which one, and whether a modifier (Ctrl, Alt, Shift, Windows)
/// was held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeyDown {
    pub vk: u16,
    pub modified: bool,
    /// Alt was held (Alt+Enter is the game's fullscreen toggle, not the chat).
    pub alt: bool,
}

/// A watched key went down (from the hook's thread, never the hook procedure itself).
fn on_key(app: &AppHandle, key: KeyDown) {
    let Some(inv) = inventory(app) else {
        return;
    };
    if !inv.watching.load(Ordering::SeqCst) || !crate::lifecycle::in_game(app) {
        log::debug!("inventory key event: ignored, not watching");
        return;
    }
    if !crate::capture::game_is_foreground() {
        log::debug!("inventory key event: ignored, the game is not in front");
        return;
    }
    // The icons' window shows the icons or the calibration (never another window's view).
    let icons_shown = hud::shows(app, hud::Showing::Inventory);
    let calibration_shown = hud::shows(app, hud::Showing::Calibrate);
    let now = Instant::now();
    if key.vk == hotkey::watch::VK_RETURN {
        // Enter opens or sends the chat line: no panel change, only whether the keys that
        // follow are typed letters.
        lock(&inv.panel).signal(Signal::Enter { alt: key.alt }, now);
        log::debug!("inventory key event: chat signal");
        return;
    }
    if key.vk == hotkey::watch::VK_SPACE {
        // The game's "close all panels" (a letter in a chat line), whatever modifier.
        let change = lock(&inv.panel).signal(Signal::Space, now);
        after_signal(app, &inv, change, "close-all signal");
        return;
    }
    if key.vk == hotkey::watch::VK_ESCAPE {
        // Escape closes the chat when one is typed, else the game's panels.
        let change = lock(&inv.panel).signal(Signal::Escape, now);
        log::debug!("inventory key event: close signal, icons {change:?}");
        game::watch_clicks(lock(&inv.panel).watches_clicks());
        // The panel closed: the bag's icons go with it.
        if !lock(&inv.panel).is_open() {
            forget_bag(app);
        }
        if calibration_shown {
            *lock(&inv.calibrating) = None;
            *lock(&inv.first_click) = None;
            hud::hide(app, Surface::Icons);
        }
        if icons_shown && !lock(&inv.panel).shows() {
            hud::hide(app, Surface::Icons);
        }
        return;
    }
    if key.modified {
        // Ctrl+B or Shift+B is not the inventory key: the panel does not change.
        log::debug!("inventory key event: ignored, a modifier was held");
        return;
    }
    if lock(&inv.panel).in_chat(now) {
        log::debug!("inventory key event: ignored, a chat line is being typed");
        return;
    }
    // The game was just checked to be in front.
    let Some(client) = game::foreground_client_rect() else {
        log::debug!("inventory key event: ignored, no game window");
        return;
    };
    let calibrating = lock(&inv.calibrating).is_some_and(|until| now < until);
    if calibrating {
        log::debug!("inventory key event: calibrating");
        // The key opened the inventory for the calibration: the panel is open.
        let mut panel = lock(&inv.panel);
        if !panel.is_open() {
            panel.signal(Signal::InventoryKey, now);
        }
        drop(panel);
        if !calibration_shown {
            *lock(&inv.first_click) = None;
            hud::show_calibration(app, client, 0);
        }
        return;
    }
    let change = lock(&inv.panel).signal(Signal::InventoryKey, now);
    log::debug!("inventory key event: icons {change:?}");
    // The key closed a dismissed panel (no poll runs for it): its mouse hook stops.
    game::watch_clicks(lock(&inv.panel).watches_clicks());
    if change != Change::Keep {
        log::info!(
            "inventory: panel {} (inventory key)",
            if lock(&inv.panel).is_open() {
                "open"
            } else {
                "closed"
            }
        );
    }
    match change {
        Change::Hide | Change::Keep => {
            if !lock(&inv.panel).is_open() {
                forget_bag(app);
            }
            if icons_shown && !lock(&inv.panel).shows() {
                hud::hide(app, Surface::Icons);
            }
        }
        Change::Show => {
            show(app);
            watch_panel(app);
        }
    }
}

/// After a signal that may close the panel: hides the icons when the panel no longer shows
/// them, and keeps the mouse hook in step (on only while the panel is open).
fn after_signal(app: &AppHandle, inv: &Inventory, change: Change, what: &str) {
    log::debug!("inventory: {what}, icons {change:?}");
    if change == Change::Hide && !lock(&inv.panel).is_open() {
        if lock(&inv.panel).watches_clicks() {
            log::info!("inventory: icons hidden, the panel left open in the game ({what})");
        } else {
            log::info!("inventory: panel closed ({what})");
        }
    }
    let (shows, clicks, open) = {
        let panel = lock(&inv.panel);
        (panel.shows(), panel.watches_clicks(), panel.is_open())
    };
    // The panel closed: the bag's icons go with it.
    if !open {
        forget_bag(app);
    }
    if !shows && hud::shows(app, hud::Showing::Inventory) {
        hud::hide(app, Surface::Icons);
    }
    game::watch_clicks(clicks);
}

/// A real left button press at the screen point (`x`, `y`) while the mouse hook runs (from
/// the hook's thread, never the hook procedure itself): on the panel's close button or off
/// the panel, the panel closes; elsewhere on it, it stays (change `inventory-close-x`).
fn on_click(app: &AppHandle, x: f64, y: f64) {
    let (Some(inv), Some(state)) = (inventory(app), app.try_state::<Arc<State>>()) else {
        return;
    };
    if !inv.watching.load(Ordering::SeqCst)
        || !crate::lifecycle::in_game(app)
        || !lock(&inv.panel).watches_clicks()
    {
        return;
    }
    // The calibration view takes its own clicks.
    if lock(&inv.calibrating).is_some() || hud::shows(app, hud::Showing::Calibrate) {
        return;
    }
    if !crate::capture::game_is_foreground() {
        return;
    }
    let Some(client) = game::foreground_client_rect() else {
        return;
    };
    let grid = geo::grid(client, &state.settings().inventory_calibration);
    let Some(spot) = grid.click_at(client, x, y) else {
        return;
    };
    // A dismissed panel (a click off it hid the icons) only waits for its X: the player's
    // other clicks in the game cost no window look.
    if !lock(&inv.panel).is_open() && spot != ClickSpot::CloseButton {
        return;
    }
    if on_own_window(app, x, y) {
        log::debug!("inventory: click on an exiled window, not the game's");
        return;
    }
    let change = lock(&inv.panel).signal(Signal::Click(spot), Instant::now());
    let what = match spot {
        ClickSpot::CloseButton => "click on the close button",
        ClickSpot::Panel => "click on the panel",
        ClickSpot::Outside => "click off the panel",
    };
    after_signal(app, &inv, change, what);
}

/// Whether the screen point is on one of exiled's visible windows (the overlay, the
/// launcher, the HUD): such a click is the player's in exiled, not in the game.
fn on_own_window(app: &AppHandle, x: f64, y: f64) -> bool {
    app.webview_windows().values().any(|w| {
        if !w.is_visible().unwrap_or(false) {
            return false;
        }
        let (Ok(p), Ok(size)) = (w.outer_position(), w.outer_size()) else {
            return false;
        };
        geo::Area {
            left: f64::from(p.x),
            top: f64::from(p.y),
            width: f64::from(size.width),
            height: f64::from(size.height),
        }
        .contains(x, y)
    })
}

/// The game log's new events: entering a zone (or going back to the character selection)
/// closes the game's panels (change `inventory-close-x`). Old lines read at the start
/// (`backfill`) change nothing.
pub fn on_log_events(app: &AppHandle, events: &[log_watcher::Event], backfill: bool) {
    let zone = events.iter().any(|e| {
        matches!(
            e,
            log_watcher::Event::ZoneEntered { .. }
                | log_watcher::Event::CharacterSelect
                | log_watcher::Event::ClientOpened
        )
    });
    if backfill || !zone {
        return;
    }
    let Some(inv) = inventory(app) else {
        return;
    };
    // A new login: what was pressed while nobody was known belongs to the login before, so
    // it is never adopted by the character proven in this one ([`list_for`]).
    let login = events.iter().any(|e| {
        matches!(
            e,
            log_watcher::Event::CharacterSelect | log_watcher::Event::ClientOpened
        )
    });
    if login && geo::drop_unknown(&mut lock(&inv.entries)) {
        inv.entries_gen.fetch_add(1, Ordering::SeqCst);
        log::debug!("inventory: a new login drops the items of an unknown character");
    }
    let change = lock(&inv.panel).signal(Signal::ZoneChange, Instant::now());
    after_signal(app, &inv, change, "zone change");
}

/// What a try to draw the icons did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drawn {
    /// The icons are on the screen.
    Icons,
    /// Nothing to draw: no remembered place and no priced slot (or the values hidden).
    Nothing,
    /// Not tried now: the game is not in front, or the app is not ready. A later try may
    /// draw them, so the poll must not take it for "nothing to draw".
    NotNow,
}

impl Drawn {
    /// The poll waits for the remembered items to change before trying again: only after a
    /// try that found nothing to draw, never after one that could not run (the game's window
    /// not readable for a moment), which would leave the icons off until the panel reopens.
    fn waits_for_change(self) -> bool {
        self == Drawn::Nothing
    }
}

/// The icons of the current league and character over the panel of the game in front:
/// every remembered place (even one without an arrow or a price yet: the HUD marks it, so
/// the player sees it was remembered) and each equipped slot the Build view priced from the
/// captured gear. `false` when there is nothing to show.
fn show(app: &AppHandle) -> bool {
    draw(app) == Drawn::Icons
}

fn draw(app: &AppHandle) -> Drawn {
    let (Some(inv), Some(state)) = (inventory(app), app.try_state::<Arc<State>>()) else {
        return Drawn::NotNow;
    };
    // Only over a panel that shows them: a caller that checked before a close came in
    // (the key, a click, a zone change on another thread) never draws them back.
    if !lock(&inv.panel).shows() {
        hide_unless_shown_by_panel(app, &inv);
        return Drawn::NotNow;
    }
    let Some(client) = game::client_rect() else {
        return Drawn::NotNow;
    };
    let settings = state.settings();
    let grid = geo::grid(client, &settings.inventory_calibration);
    let area = grid.icons_area().rect();
    // The equipped values hotkey hides the equipment slots' icons (change
    // `gear-equipped-only`).
    let values = settings.show_gear_values;
    // The item of the F2 badge on the screen is drawn by the badge alone (one pill per item).
    let badge = hud::badge_id(app);
    restore_saved_gear(app, &inv, &state);
    let (mut icons, pressed) = {
        let mut entries = lock(&inv.entries);
        let list = list_for(&mut entries, key(&state));
        remembered_icons(list, values, badge, &grid, area)
    };
    if values {
        icons.extend(gear_icons(&state, &grid, area, &pressed));
    }
    if icons.is_empty() {
        log::debug!("inventory: nothing remembered, no icon to show");
        // Nothing left to draw (F10 turned the equipped values off, the bag was forgotten):
        // what the window still shows goes too, so no old value stays on screen (R-INV-008).
        if hud::shows(app, hud::Showing::Inventory) {
            hud::hide(app, Surface::Icons);
        }
        return Drawn::Nothing;
    }
    let notice = live_notice(*lock(&inv.notice), Instant::now());
    let places = icons.len();
    if hud::show_icons(app, area, icons, notice) {
        log::debug!("inventory: icons shown on {places} places");
    }
    // A close that came in while they were drawn (its hide may have run before this show):
    // they go now, so nothing stays floating over a closed panel (R-INV-004).
    if !lock(&inv.panel).shows() {
        hide_unless_shown_by_panel(app, &inv);
        return Drawn::NotNow;
    }
    Drawn::Icons
}

/// The first time the icons draw for a character in this run of the game, puts back the
/// equipped items saved for it (`profiles.json`): they were remembered in memory only, so
/// closing exiled or the game (or a reboot) lost the icons, their price tags and their
/// details (R-INV-013). Each comes back with its saved price, else the captured gear's
/// last price, and its arrow is computed again. Nothing is searched. Once per character
/// and run: **Clear** stays cleared, and an F2 press always wins over what was saved.
fn restore_saved_gear(app: &AppHandle, inv: &Inventory, state: &Arc<State>) {
    let key = key(state);
    // Checked before the saved gear is copied: this runs on every draw.
    if lock(&inv.restored).contains(&key) {
        return;
    }
    let saved = state.gear.equipped_items();
    if saved.is_empty() {
        return;
    }
    lock(&inv.restored).insert(key.clone());
    let league = state.pricer.current_league();
    let priced: HashMap<EquipSlot, Amount> = state
        .builds
        .with_gear_cost(league.as_deref(), gear_prices)
        .unwrap_or_default()
        .into_iter()
        .collect();
    let entries: Vec<Remembered<Entry>> = saved
        .into_iter()
        .filter_map(|saved| {
            let slot = EquipSlot::from_pob_name(&saved.slot)?;
            let place = Place::Slot { slot };
            let item = saved.item;
            // The saved result gives the tag and the details; without it (a file from
            // before it was kept) the saved price, else the captured gear's last price.
            let result = saved
                .result
                .as_ref()
                .map(|r| crate::gear::restored_event(&item, r));
            let amount = saved
                .result
                .as_ref()
                .and_then(|r| r.quote.as_ref())
                .map(|q| Amount {
                    amount: q.value,
                    unit: q.unit.clone(),
                })
                .or_else(|| {
                    saved.price.map(|p| Amount {
                        amount: p.value,
                        unit: p.unit,
                    })
                })
                .or_else(|| priced.get(&slot).cloned());
            Some(Remembered {
                place,
                identity: identity(&item, place),
                data: Entry {
                    id: state.check_seq.fetch_add(1, Ordering::SeqCst) + 1,
                    item,
                    result,
                    trend: None,
                    price: amount,
                },
            })
        })
        .collect();
    let back: Vec<(u64, Item)> = {
        let mut remembered = lock(&inv.entries);
        let list = list_for(&mut remembered, key);
        let before: Vec<u64> = list.iter().map(|e| e.data.id).collect();
        geo::restore_equipped(list, entries);
        list.iter()
            .filter(|e| !before.contains(&e.data.id))
            .map(|e| (e.data.id, e.data.item.clone()))
            .collect()
    };
    if back.is_empty() {
        return;
    }
    log::info!(
        "inventory: {} equipped items put back from the saved gear",
        back.len()
    );
    inv.entries_gen.fetch_add(1, Ordering::SeqCst);
    for (id, item) in back {
        let (app, state) = (app.clone(), state.clone());
        tauri::async_runtime::spawn(async move {
            if let Some(v) = hud::verdict(&state, &item).await {
                update(&app, id, |e| e.trend = Some(v.trend));
            }
        });
    }
}

/// Hides the icons window unless the panel shows the icons or a calibration uses the window:
/// called after the panel was found not showing them, whatever the HUD believes is on screen
/// (a hide that raced a show left the window up with no view).
fn hide_unless_shown_by_panel(app: &AppHandle, inv: &Inventory) {
    if lock(&inv.panel).shows() || hud::shows(app, hud::Showing::Calibrate) {
        return;
    }
    hud::hide(app, Surface::Icons);
}

/// The icons of the remembered places that show with the equipped values `values` (the bag
/// always, the equipment slots only with the values on), except the item of the F2 badge
/// on the screen (`badge`), and every equipment slot an F2 press remembered (the captured
/// gear's price never covers one): `domain::inventory::drawn`.
fn remembered_icons(
    entries: &[Remembered<Entry>],
    values: bool,
    badge: Option<u64>,
    grid: &Grid,
    area: ScreenRect,
) -> (Vec<hud::Icon>, Vec<EquipSlot>) {
    let (drawn, pressed) = geo::drawn(entries, values, badge, |e| e.id);
    let icons = drawn
        .into_iter()
        .map(|e| hud::Icon {
            id: Some(e.data.id),
            slot: None,
            area: hud::percent_of(area, grid.place_area(e.place)),
            equipped: matches!(e.place, Place::Slot { .. }),
            trend: e.data.trend,
            price: e.data.price.clone(),
        })
        .collect();
    (icons, pressed)
}

/// The notice still drawn over the icons at `now`.
fn live_notice(notice: Option<(hud::Toast, Instant)>, now: Instant) -> Option<hud::Toast> {
    notice.and_then(|(toast, until)| (now < until).then_some(toast))
}

/// The equipped slots the Build view priced from the captured gear (its last price in the
/// current league, never a new one), except the slots an F2 press already remembered.
fn gear_icons(
    state: &State,
    grid: &Grid,
    area: ScreenRect,
    pressed: &[EquipSlot],
) -> Vec<hud::Icon> {
    let league = state.pricer.current_league();
    let Some(prices) = state.builds.with_gear_cost(league.as_deref(), gear_prices) else {
        return Vec::new();
    };
    prices
        .into_iter()
        .filter(|(slot, _)| !pressed.contains(slot))
        .map(|(slot, price)| hud::Icon {
            id: None,
            slot: Some(slot.pob_name().to_owned()),
            area: hud::percent_of(area, grid.slot_area(slot)),
            equipped: true,
            trend: None,
            price: Some(price),
        })
        .collect()
}

/// Each equipped slot's price in a captured gear price: the recommended tier (else the
/// budget, else the ideal one), in Divine Orbs from one divine up, else in the result's own
/// unit (as the badge shows them).
fn gear_prices(cost: &pricing::BuildCost) -> Vec<(EquipSlot, Amount)> {
    let Some(unit) = cost.unit.clone() else {
        return Vec::new();
    };
    cost.slots
        .iter()
        .filter_map(|s| {
            let value = s.price.recommended.or(s.price.budget).or(s.price.ideal)?;
            let amount = match cost.divine_price {
                Some(div) if div > 0.0 && value >= div => Amount {
                    amount: value / div,
                    unit: "Divine Orb".into(),
                },
                _ => Amount {
                    amount: value,
                    unit: unit.clone(),
                },
            };
            Some(
                s.slots
                    .iter()
                    .filter_map(|n| EquipSlot::from_pob_name(n))
                    .map(move |slot| (slot, amount.clone()))
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect()
}

/// Starts the panel poll, replacing an older one, while the panel is believed open. With the
/// icons on the screen it reads the cursor every [`POLL_EVERY`] (the icons' hit test, the
/// cursor rule) and which window is in front every [`FOREGROUND_EVERY`] ticks. With the
/// panel open but the icons hidden (the game in the background, the cursor away) it does
/// no hit test and no HUD work: it only waits, every [`HIDDEN_POLL_EVERY`], for the game or
/// the cursor to come back, the only events that show them again (neither is observable
/// without a look). It stops when the panel closes, the hook stops or the game closes. It
/// only reads the cursor position and the foreground window.
fn watch_panel(app: &AppHandle) {
    let Some(inv) = inventory(app) else {
        return;
    };
    let id = inv.poll.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("inventory-panel".into())
        .spawn(move || {
            let mut tick: u32 = 0;
            let mut grid: Option<Grid> = None;
            let mut in_front = true;
            // The calibrations, read again only when a save changed them.
            let mut calibrations: (u64, Vec<Calibration>) = (u64::MAX, Vec::new());
            // The entries' generation a show found nothing to draw for: not tried again
            // until they change or the icons hide and show again.
            let mut empty_at: Option<u64> = None;
            let mut shown_before = true;
            loop {
                let shows = inventory(&app).is_some_and(|inv| lock(&inv.panel).shows());
                std::thread::sleep(if shows { POLL_EVERY } else { HIDDEN_POLL_EVERY });
                let Some(inv) = inventory(&app) else {
                    return;
                };
                if inv.poll.load(Ordering::SeqCst) != id
                    || !inv.watching.load(Ordering::SeqCst)
                    || !lock(&inv.panel).is_open()
                {
                    hud::set_icons_clickable(&app, false);
                    if inv.poll.load(Ordering::SeqCst) == id {
                        // A dismissed panel (a click off it) is still watched for its X.
                        game::watch_clicks(
                            inv.watching.load(Ordering::SeqCst)
                                && lock(&inv.panel).watches_clicks(),
                        );
                        // The panel closed: nothing of it stays on the screen, even when a
                        // draw raced the close's hide.
                        if !lock(&inv.panel).shows() && hud::shows(&app, hud::Showing::Inventory) {
                            hud::hide(&app, Surface::Icons);
                        }
                    }
                    return;
                }
                let now = Instant::now();
                if !shows || tick.is_multiple_of(FOREGROUND_EVERY) {
                    let front = crate::capture::game_is_foreground();
                    if front != in_front {
                        in_front = front;
                        let change = lock(&inv.panel).signal(Signal::Foreground(front), now);
                        log::debug!("inventory: game in front {front}, icons {change:?}");
                    }
                    if front && let Some(client) = game::foreground_client_rect() {
                        let calibration_gen = CALIBRATION_GEN.load(Ordering::SeqCst);
                        if calibrations.0 != calibration_gen {
                            let list = app
                                .try_state::<Arc<State>>()
                                .map(|s| {
                                    s.settings
                                        .read()
                                        .unwrap_or_else(PoisonError::into_inner)
                                        .inventory_calibration
                                        .clone()
                                })
                                .unwrap_or_default();
                            calibrations = (calibration_gen, list);
                        }
                        grid = Some(geo::grid(client, &calibrations.1));
                    }
                }
                tick = tick.wrapping_add(1);
                // The mouse hook only while the panel is open with the game in front.
                game::watch_clicks(lock(&inv.panel).watches_clicks());
                let cursor = game::cursor();
                if in_front && let (Some(c), Some(g)) = (cursor, grid) {
                    let on_panel = g.panel_area().contains(c.0, c.1);
                    let change = lock(&inv.panel).signal(Signal::Cursor(on_panel), now);
                    if change != Change::Keep {
                        log::debug!("inventory: cursor on the panel {on_panel}, icons {change:?}");
                    }
                }
                let shows_now = lock(&inv.panel).shows();
                if shows_now && !shown_before {
                    // Shown again: try even if the last try found nothing.
                    empty_at = None;
                }
                shown_before = shows_now;
                let entries_gen = inv.entries_gen.load(Ordering::SeqCst);
                let may_show = empty_at != Some(entries_gen);
                if !reconcile(&app, &inv, cursor, may_show) {
                    empty_at = Some(entries_gen);
                }
            }
        });
    if let Err(e) = spawned {
        log::warn!("could not start the inventory panel poll: {e}");
    }
}

/// Puts the screen in step with the panel: the icons show in their own window while the
/// panel shows them (whatever the other windows show: the F2 badge, a toast, the guide, the
/// question or the overlay; change `independent-overlay-windows`), except during the
/// calibration, which uses that window; they hide when the panel does not show them, and
/// take clicks only under the cursor. A show is tried only when `may_show`; `false` when one
/// was tried and showed nothing.
fn reconcile(app: &AppHandle, inv: &Inventory, cursor: Option<(f64, f64)>, may_show: bool) -> bool {
    let shows = lock(&inv.panel).shows();
    let icons_shown = hud::shows(app, hud::Showing::Inventory);
    let calibration_shown = hud::shows(app, hud::Showing::Calibrate);
    let mut shown = true;
    match (shows, icons_shown || calibration_shown) {
        // Nothing to show leaves the window hidden (the panel stays open).
        (true, false) if may_show && crate::lifecycle::shown(app) => {
            // Only "nothing to draw" waits for a change; a try the game's focus or
            // window blocked is tried again on the next tick.
            shown = !draw(app).waits_for_change();
        }
        (false, true) if icons_shown => hud::hide(app, Surface::Icons),
        _ => {}
    }
    let over_icon = shows && cursor.is_some_and(|(x, y)| hud::icon_hit(app, x, y));
    hud::set_icons_clickable(app, over_icon);
    shown
}

/// **Calibrate** in the settings: the overlay hides and the next inventory key press (the
/// inventory open, the game in front) shows the two click targets over the game.
#[tauri::command]
pub fn inventory_calibrate_start(app: AppHandle) -> Result<(), String> {
    let inv = inventory(&app).ok_or("not ready")?;
    if !inv.watching.load(Ordering::SeqCst) {
        return Err("inventory_icons_off".into());
    }
    let id = inv.calibration_id.fetch_add(1, Ordering::SeqCst) + 1;
    *lock(&inv.calibrating) = Some(Instant::now() + CALIBRATION_FOR);
    *lock(&inv.first_click) = None;
    if let Some(window) = app.get_webview_window(OVERLAY) {
        let _ = crate::overlay::hide(&window);
    }
    forget_bag(&app);
    hud::toast(&app, hud::Toast::OpenInventory);
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(CALIBRATION_FOR)).await;
        // Ends this calibration even when its flag was already cleared (a failed save):
        // the view never stays over the game.
        if let Some(inv) = inventory(&app2)
            && inv.calibration_id.load(Ordering::SeqCst) == id
        {
            *lock(&inv.calibrating) = None;
            *lock(&inv.first_click) = None;
            if hud::shows(&app2, hud::Showing::Calibrate) {
                hud::hide(&app2, Surface::Icons);
            }
        }
    });
    Ok(())
}

/// A click on the calibration view, in physical pixels from the client area's top-left
/// corner (the view covers it exactly). The second click saves the calibration of this
/// client size.
#[tauri::command]
pub async fn inventory_calibrate_click(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    x: i32,
    y: i32,
) -> Result<bool, String> {
    let inv = inventory(&app).ok_or("not ready")?;
    let client = hud::calibration_client(&app).ok_or("no calibration running")?;
    let first = lock(&inv.first_click).take();
    let Some((first_client, first)) = first.filter(|(c, _)| *c == client) else {
        *lock(&inv.first_click) = Some((client, (x, y)));
        hud::show_calibration(&app, client, 1);
        return Ok(false);
    };
    let Some(calibration) = Calibration::from_clicks(first_client, first, (x, y)) else {
        // A slip: start over from the first cell.
        hud::show_calibration(&app, client, 0);
        return Ok(false);
    };
    *lock(&inv.calibrating) = None;
    if let Err(e) = save_calibration(state.inner(), Some(calibration), client).await {
        // The view must not stay over the game waiting for clicks that do nothing.
        hud::hide(&app, Surface::Icons);
        log::warn!("could not save the inventory calibration: {e}");
        return Err(e);
    }
    // The calibration view leaves the game (the toast has its own window now): the panel
    // poll draws the icons again with the new calibration.
    hud::hide(&app, Surface::Icons);
    hud::toast(&app, hud::Toast::Calibrated);
    Ok(true)
}

/// The calibration view's cancel button.
#[tauri::command]
pub fn inventory_calibrate_cancel(app: AppHandle) {
    if let Some(inv) = inventory(&app) {
        *lock(&inv.calibrating) = None;
        *lock(&inv.first_click) = None;
    }
    if hud::shows(&app, hud::Showing::Calibrate) {
        hud::hide(&app, Surface::Icons);
    }
}

/// **Use the default layout**: forgets every calibration.
#[tauri::command]
pub async fn inventory_calibration_reset(
    state: tauri::State<'_, Arc<State>>,
) -> Result<(), String> {
    let state = state.inner().clone();
    let _guard = state.save_lock.lock().await;
    let mut next = state.settings();
    next.inventory_calibration.clear();
    write(&state, next).await
}

/// The equipped values hotkey (`hotkey::Action::GearValues`, change `gear-equipped-only`):
/// flips whether the equipment slots' values show, saves it in `settings.json`, and says
/// "Values: on/off". With the inventory's icons on the screen, they are drawn again at once
/// with the new choice and the words over them (a toast in their place would leave them
/// hidden until it fades); otherwise a toast says it. Sends nothing to the game and reads
/// nothing.
pub fn on_gear_values_hotkey(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(state) = app.try_state::<Arc<State>>().map(|s| s.inner().clone()) else {
            return;
        };
        // Held until the screen says it, so two quick presses never show their words out
        // of order.
        let _guard = state.save_lock.lock().await;
        let shown = {
            let next = state.settings().with_gear_values_toggled();
            let shown = next.show_gear_values;
            if let Err(e) = write(&state, next).await {
                // Not saved, so not changed: say nothing that is not true.
                log::warn!("equipped values: {e}");
                return;
            }
            shown
        };
        log::info!("equipped values {}", if shown { "shown" } else { "hidden" });
        let toast = if shown {
            hud::Toast::ValuesOn
        } else {
            hud::Toast::ValuesOff
        };
        let Some(inv) = inventory(&app) else {
            hud::toast(&app, toast);
            return;
        };
        // The poll tries the icons again with the new choice.
        inv.entries_gen.fetch_add(1, Ordering::SeqCst);
        if values_redraw(&inv, &app) {
            let until = Instant::now() + hud::TOAST_FOR;
            *lock(&inv.notice) = Some((toast, until));
            if draw(&app) == Drawn::Icons {
                clear_notice_after(&app, until);
                return;
            }
            *lock(&inv.notice) = None;
        }
        hud::toast(&app, toast);
    });
}

/// The equipped values hotkey draws the icons again in place (the panel shows them and the
/// icons' window is not calibrating) rather than a toast.
fn values_redraw(inv: &Inventory, app: &AppHandle) -> bool {
    inv.watching.load(Ordering::SeqCst)
        && crate::lifecycle::shown(app)
        && lock(&inv.panel).shows()
        && !hud::shows(app, hud::Showing::Calibrate)
}

/// Draws the icons again without the notice once it ends (`until`), unless a newer press
/// put a newer one.
fn clear_notice_after(app: &AppHandle, until: Instant) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        std::thread::sleep(until.saturating_duration_since(Instant::now()));
        let Some(inv) = inventory(&app) else {
            return;
        };
        {
            let mut notice = lock(&inv.notice);
            if live_notice(*notice, Instant::now()).is_some() {
                return;
            }
            *notice = None;
        }
        // The panel closed meanwhile: its own signal hides the icons, never drawn again here.
        if !lock(&inv.panel).shows() {
            return;
        }
        if hud::shows(&app, hud::Showing::Inventory) && !show(&app) {
            hud::hide(&app, Surface::Icons);
        }
    });
}

/// **Clear**: forgets the remembered items.
#[tauri::command]
pub fn inventory_clear(app: AppHandle) {
    forget_all(&app);
    if hud::shows(&app, hud::Showing::Inventory) {
        hud::hide(&app, Surface::Icons);
    }
}

/// A click on an icon: the overlay opens on that press's stored item and result (no new
/// lookup: the item view's own buttons search again on the player's click), or, for a slot
/// priced from the captured gear, on the Build view. Never takes the focus from the game;
/// the icons stay while the panel is open.
#[tauri::command]
pub fn inventory_open(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    id: Option<u64>,
    slot: Option<String>,
) -> Result<(), String> {
    let state = state.inner().clone();
    let window = app
        .get_webview_window(OVERLAY)
        .ok_or("the overlay window is missing")?;
    if let Some(id) = id {
        let inv = inventory(&app).ok_or("not ready")?;
        let (item, result) = {
            let mut entries = lock(&inv.entries);
            let entry = list_for(&mut entries, key(&state))
                .iter()
                .find(|e| e.data.id == id)
                .ok_or("this item is no longer remembered")?;
            (entry.data.item.clone(), entry.data.result.clone())
        };
        // The stored item becomes the last check, with its price when it had one, under a
        // new check id the entry follows (a "Check price" click then updates the icon).
        let check_id = state.set_last_check(Some(item.clone()));
        if let Some(CheckEvent::Priced { quote, .. }) = &result {
            state.set_last_quote(check_id, (**quote).clone());
        }
        {
            let mut entries = lock(&inv.entries);
            if let Some(e) = entries.values_mut().flatten().find(|e| e.data.id == id) {
                e.data.id = check_id;
            }
            // The item that press saved as gear follows the new id for its price.
            state.gear.repoint_pressed(id, check_id);
        }
        inv.entries_gen.fetch_add(1, Ordering::SeqCst);
        log::info!(
            "inventory: icon clicked, stored result shown ({})",
            if result.is_some() {
                "with its price"
            } else {
                "not priced"
            }
        );
        crate::overlay::show(&window, &state);
        let _ = window.emit(
            "check",
            CheckEvent::Parsed {
                item,
                pricing: result.is_some(),
                stored: true,
                gear: None,
            },
        );
        if let Some(result) = result {
            let _ = window.emit("check", result);
        }
    } else if slot.is_some() {
        log::info!("inventory: equipped icon clicked, Build view shown");
        crate::overlay::show(&window, &state);
        let _ = app.emit_to(OVERLAY, "open-build", ());
    } else {
        return Err("nothing to open".into());
    }
    // The icons stay: the overlay's show hides no HUD window (change
    // `independent-overlay-windows`).
    Ok(())
}

/// Number of remembered items of the current league and character, for the settings.
#[tauri::command]
pub fn inventory_count(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> usize {
    inventory(&app).map_or(0, |inv| {
        lock(&inv.entries)
            .get(&key(state.inner()))
            .map_or(0, Vec::len)
    })
}

async fn save_calibration(
    state: &Arc<State>,
    calibration: Option<Calibration>,
    client: ScreenRect,
) -> Result<(), String> {
    let _guard = state.save_lock.lock().await;
    let mut next = state.settings();
    next.inventory_calibration
        .retain(|c| (c.client_width, c.client_height) != (client.width, client.height));
    next.inventory_calibration.extend(calibration);
    write(state, next).await
}

/// Writes `next` to `settings.json` (the caller holds the save lock) and keeps it.
async fn write(state: &Arc<State>, next: settings::Settings) -> Result<(), String> {
    let file = state.settings_file.clone();
    let to_save = next.clone();
    tauri::async_runtime::spawn_blocking(move || settings::save(&file, &to_save))
        .await
        .map_err(|e| format!("could not save settings: {e}"))?
        .map_err(|e| format!("could not save settings: {e}"))?;
    *state
        .settings
        .write()
        .unwrap_or_else(PoisonError::into_inner) = next;
    CALIBRATION_GEN.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(slots: serde_json::Value) -> pricing::BuildCost {
        let pending = serde_json::json!({"status": "pending"});
        let total = serde_json::json!({"value": 0.0, "missing": 0, "compared": 0.0});
        serde_json::from_value(serde_json::json!({
            "league": "Standard",
            "unit": "Exalted Orb",
            "divine_price": 400.0,
            "slots": slots.as_array().unwrap().iter().map(|s| {
                let mut s = s.clone();
                s["rarity"] = "rare".into();
                s["source"] = "trade".into();
                s["tiers"] = serde_json::json!({
                    "budget": pending, "recommended": pending, "ideal": pending
                });
                s
            }).collect::<Vec<_>>(),
            "totals": {"budget": total, "recommended": total, "ideal": total},
            "trade_enabled": true,
            "searches": 0,
            "stopped": null,
        }))
        .unwrap()
    }

    #[test]
    fn captured_gear_prices_per_equipped_slot() {
        let c = cost(serde_json::json!([
            {"slots": ["Helmet"], "name": "Hood",
             "price": {"budget": 3.0, "recommended": 4.0, "ideal": 9.0}},
            {"slots": ["Amulet"], "name": "Amulet",
             "price": {"budget": null, "recommended": 800.0, "ideal": null}},
            // No price in any tier: no icon.
            {"slots": ["Boots"], "name": "Boots",
             "price": {"budget": null, "recommended": null, "ideal": null}},
            // Only the budget tier.
            {"slots": ["Ring 1"], "name": "Ring",
             "price": {"budget": 2.0, "recommended": null, "ideal": null}},
            // A slot the panel does not show.
            {"slots": ["Weapon 1 Swap"], "name": "Bow",
             "price": {"budget": 1.0, "recommended": 1.0, "ideal": 1.0}},
        ]));
        let prices = gear_prices(&c);
        assert_eq!(
            prices,
            vec![
                (
                    EquipSlot::Helmet,
                    Amount {
                        amount: 4.0,
                        unit: "Exalted Orb".into()
                    }
                ),
                (
                    EquipSlot::Amulet,
                    Amount {
                        amount: 2.0,
                        unit: "Divine Orb".into()
                    }
                ),
                (
                    EquipSlot::Ring1,
                    Amount {
                        amount: 2.0,
                        unit: "Exalted Orb".into()
                    }
                ),
            ]
        );
    }

    #[test]
    fn no_unit_no_gear_icons() {
        let mut c = cost(serde_json::json!([
            {"slots": ["Helmet"], "name": "Hood",
             "price": {"budget": 3.0, "recommended": 4.0, "ideal": 9.0}},
        ]));
        c.unit = None;
        assert!(gear_prices(&c).is_empty());
    }

    fn remembered(id: u64, place: Place) -> Remembered<Entry> {
        let text = "Item Class: Stackable Currency\nRarity: Currency\nExalted Orb\n--------\nStack Size: 3/20\n";
        let item = item_parser::parse(text).unwrap();
        Remembered {
            place,
            identity: id,
            data: Entry {
                id,
                item,
                result: None,
                trend: None,
                price: None,
            },
        }
    }

    /// F10 off then on with the inventory open: the equipped slots' icons go and come back
    /// in the same panel, the bag's icon stays through both (spec `hotkeys`, "Tecla de
    /// valores do equipamento").
    #[test]
    fn values_off_then_on_brings_the_equipped_icons_back() {
        let client = ScreenRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let grid = geo::grid(client, &[]);
        let area = grid.icons_area().rect();
        let entries = vec![
            remembered(
                1,
                Place::Slot {
                    slot: EquipSlot::Helmet,
                },
            ),
            remembered(2, Place::Cell(geo::Cell { column: 3, row: 1 })),
        ];
        let ids = |values| {
            let (icons, pressed) = remembered_icons(&entries, values, None, &grid, area);
            assert_eq!(pressed, vec![EquipSlot::Helmet]);
            icons.into_iter().map(|i| i.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(true), vec![Some(1), Some(2)]);
        assert_eq!(ids(false), vec![Some(2)]);
        assert_eq!(ids(true), vec![Some(1), Some(2)]);
        // The helmet's F2 badge on the screen: the badge is its one pill, and its slot stays
        // pressed (no captured gear price in its place).
        let (icons, pressed) = remembered_icons(&entries, true, Some(1), &grid, area);
        assert_eq!(
            icons.into_iter().map(|i| i.id).collect::<Vec<_>>(),
            vec![Some(2)]
        );
        assert_eq!(pressed, vec![EquipSlot::Helmet]);
    }

    /// The regression: a draw that could not run (no client rect for a moment) after F10
    /// turned the values back on must not stop the poll from trying again.
    #[test]
    fn only_nothing_to_draw_waits_for_a_change() {
        assert!(Drawn::Nothing.waits_for_change());
        assert!(!Drawn::NotNow.waits_for_change());
        assert!(!Drawn::Icons.waits_for_change());
    }

    #[test]
    fn the_values_notice_ends_on_time() {
        let now = Instant::now();
        let until = now + hud::TOAST_FOR;
        let notice = Some((hud::Toast::ValuesOn, until));
        assert_eq!(live_notice(notice, now), Some(hud::Toast::ValuesOn));
        assert_eq!(live_notice(notice, until), None);
        assert_eq!(live_notice(None, now), None);
    }
}

/// The game window and the passive key hook (Windows only).
pub(crate) mod game {
    use super::*;

    /// The game's client area, when Path of Exile 2 is the foreground window.
    pub fn client_rect() -> Option<ScreenRect> {
        if !crate::capture::game_is_foreground() {
            return None;
        }
        foreground_client_rect()
    }

    /// The client area of the foreground window, for a caller that just checked that it is
    /// the game (`capture::game_is_foreground`): not checked again.
    pub fn foreground_client_rect() -> Option<ScreenRect> {
        #[cfg(windows)]
        {
            win::foreground_client_rect()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    /// The cursor in physical screen pixels (`GetCursorPos`, read directly: no trip through
    /// the event loop, which the poll would wait on every tick).
    pub fn cursor() -> Option<(f64, f64)> {
        #[cfg(windows)]
        {
            win::cursor()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn watch(app: &AppHandle, vk: u16) {
        #[cfg(windows)]
        win::watch(app, vk);
        #[cfg(not(windows))]
        let _ = (app, vk);
    }

    pub fn unwatch() {
        #[cfg(windows)]
        win::unwatch();
    }

    /// Installs (`true`) or removes the passive mouse hook, and lets Space out of the key
    /// hook or not: on only while the panel is believed open with the game in front. Cheap
    /// when nothing changes (called on every poll tick).
    pub fn watch_clicks(on: bool) {
        #[cfg(windows)]
        win::watch_clicks(on);
        #[cfg(not(windows))]
        let _ = on;
    }

    #[cfg(windows)]
    mod win {
        use std::sync::OnceLock;
        use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
        use std::sync::mpsc::{SyncSender, sync_channel};

        use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, RECT, WPARAM};
        use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CallNextHookEx, GetClientRect, GetCursorPos, GetForegroundWindow, GetMessageW,
            HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN, LLKHF_INJECTED, LLMHF_INJECTED, MSG,
            MSLLHOOKSTRUCT, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
            WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_KEYDOWN, WM_LBUTTONDOWN, WM_QUIT,
            WM_SYSKEYDOWN,
        };

        use super::super::{AppHandle, KeyDown, ScreenRect, on_click, on_key};
        use hotkey::watch::{VK_ESCAPE, VK_RETURN, VK_SPACE};

        /// What leaves the hook procedures, for the thread that acts on it.
        enum Input {
            Key(KeyDown),
            /// A left button press, in physical screen pixels.
            Click(i32, i32),
        }

        /// Asks the hook thread to install or remove the mouse hook (after [`CLICKS`]).
        const WM_SYNC_CLICKS: u32 = WM_APP + 1;

        pub fn cursor() -> Option<(f64, f64)> {
            let mut p = POINT { x: 0, y: 0 };
            // SAFETY: `p` is a valid out pointer; a read of the cursor position only.
            (unsafe { GetCursorPos(&mut p) } != 0).then(|| (f64::from(p.x), f64::from(p.y)))
        }

        pub fn foreground_client_rect() -> Option<ScreenRect> {
            // SAFETY: no arguments; returns a window handle or null.
            let hwnd = unsafe { GetForegroundWindow() };
            if hwnd.is_null() {
                return None;
            }
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let mut origin = POINT { x: 0, y: 0 };
            // SAFETY: `hwnd` is a window handle (a stale one makes the calls fail) and both
            // out pointers are valid locals.
            let ok = unsafe {
                GetClientRect(hwnd, &mut rect) != 0 && ClientToScreen(hwnd, &mut origin) != 0
            };
            let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
            (ok && width > 0 && height > 0).then_some(ScreenRect {
                x: origin.x,
                y: origin.y,
                width: width as u32,
                height: height as u32,
            })
        }

        /// The inventory key's virtual-key code (0 = none).
        static KEY: AtomicU16 = AtomicU16::new(0);
        static KEY_DOWN: AtomicBool = AtomicBool::new(false);
        static ESC_DOWN: AtomicBool = AtomicBool::new(false);
        static ENTER_DOWN: AtomicBool = AtomicBool::new(false);
        static SPACE_DOWN: AtomicBool = AtomicBool::new(false);
        /// The panel is believed open: the mouse hook should run and Space leaves the key
        /// hook.
        static CLICKS: AtomicBool = AtomicBool::new(false);
        /// The hook thread's id while it runs ([`STARTING`] while it starts, 0 = none).
        static THREAD: AtomicU32 = AtomicU32::new(0);
        const STARTING: u32 = u32::MAX;
        /// Keys and clicks from the hooks to the thread that acts on them.
        static TX: OnceLock<SyncSender<Input>> = OnceLock::new();

        /// Whether Ctrl, Alt, Shift or a Windows key is held now.
        fn modifier_held() -> bool {
            [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
                .into_iter()
                // SAFETY: plain query of a virtual key's state; no pointers.
                .any(|vk| unsafe { GetAsyncKeyState(i32::from(vk)) } as u16 & 0x8000 != 0)
        }

        /// The hook procedure: looks at the key and always passes it on. Only the inventory
        /// key, Escape and Enter (and Space while the panel is believed open), only their
        /// first key-down, never injected keys, leave it (with whether a modifier was
        /// held), through a non-blocking send.
        unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            if code == HC_ACTION as i32 && lparam != 0 {
                // SAFETY: for WH_KEYBOARD_LL with HC_ACTION, `lparam` points to a
                // KBDLLHOOKSTRUCT valid for the duration of the call.
                let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
                let vk = kb.vkCode as u16;
                let held = if vk != 0 && vk == KEY.load(Ordering::Relaxed) {
                    Some(&KEY_DOWN)
                } else if vk == VK_ESCAPE {
                    Some(&ESC_DOWN)
                } else if vk == VK_RETURN {
                    Some(&ENTER_DOWN)
                } else if vk == VK_SPACE && CLICKS.load(Ordering::Relaxed) {
                    Some(&SPACE_DOWN)
                } else {
                    None
                };
                if let Some(held) = held
                    && kb.flags & LLKHF_INJECTED == 0
                {
                    let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                    if !down {
                        held.store(false, Ordering::Relaxed);
                    } else if !held.swap(true, Ordering::Relaxed)
                        && let Some(tx) = TX.get()
                    {
                        let _ = tx.try_send(Input::Key(KeyDown {
                            vk,
                            modified: modifier_held(),
                            alt: kb.flags & LLKHF_ALTDOWN != 0,
                        }));
                    }
                }
            }
            // SAFETY: passes the event on unchanged, as every hook must; the key is never
            // swallowed.
            unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
        }

        /// The mouse hook procedure: looks at the event and always passes it on. Only a real
        /// (not injected) left button press leaves it, as its position, through a
        /// non-blocking send; movement, other buttons and the wheel never do.
        unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            if code == HC_ACTION as i32 && wparam as u32 == WM_LBUTTONDOWN && lparam != 0 {
                // SAFETY: for WH_MOUSE_LL with HC_ACTION, `lparam` points to an
                // MSLLHOOKSTRUCT valid for the duration of the call.
                let ms = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
                if ms.flags & LLMHF_INJECTED == 0
                    && let Some(tx) = TX.get()
                {
                    let _ = tx.try_send(Input::Click(ms.pt.x, ms.pt.y));
                }
            }
            // SAFETY: passes the event on unchanged, as every hook must; the click is never
            // swallowed.
            unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
        }

        pub fn watch_clicks(on: bool) {
            if CLICKS.swap(on, Ordering::SeqCst) == on {
                return;
            }
            SPACE_DOWN.store(false, Ordering::SeqCst);
            let thread = THREAD.load(Ordering::SeqCst);
            if thread != 0 && thread != STARTING {
                // SAFETY: posts a message to the hook thread's queue; a gone thread fails.
                unsafe { PostThreadMessageW(thread, WM_SYNC_CLICKS, 0, 0) };
            }
        }

        /// On the hook thread: installs or removes the mouse hook after [`CLICKS`].
        fn sync_clicks(handle: &mut HHOOK) {
            let want = CLICKS.load(Ordering::SeqCst);
            if want && handle.is_null() {
                // SAFETY: a low-level mouse hook for every thread of the desktop, on this
                // thread's message loop; `mouse_hook` lives for the whole program.
                *handle = unsafe {
                    SetWindowsHookExW(
                        WH_MOUSE_LL,
                        Some(mouse_hook),
                        GetModuleHandleW(std::ptr::null()),
                        0,
                    )
                };
                if handle.is_null() {
                    log::warn!("could not observe the clicks on the inventory");
                } else {
                    log::debug!("observing left clicks while the inventory is open (passive)");
                }
            } else if !want && !handle.is_null() {
                // SAFETY: the handle this thread installed.
                unsafe { UnhookWindowsHookEx(*handle) };
                *handle = std::ptr::null_mut();
                log::debug!("stopped observing left clicks");
            }
        }

        pub fn watch(app: &AppHandle, vk: u16) {
            KEY.store(vk, Ordering::SeqCst);
            // A key-up missed while the hook was off (or the key changed) must not swallow
            // the next press as a repeat.
            KEY_DOWN.store(false, Ordering::SeqCst);
            ESC_DOWN.store(false, Ordering::SeqCst);
            ENTER_DOWN.store(false, Ordering::SeqCst);
            SPACE_DOWN.store(false, Ordering::SeqCst);
            TX.get_or_init(|| {
                let (tx, rx) = sync_channel::<Input>(8);
                let app = app.clone();
                std::thread::Builder::new()
                    .name("inventory-key".into())
                    .spawn(move || {
                        while let Ok(input) = rx.recv() {
                            match input {
                                Input::Key(key) => on_key(&app, key),
                                Input::Click(x, y) => on_click(&app, f64::from(x), f64::from(y)),
                            }
                        }
                    })
                    .ok();
                tx
            });
            if THREAD
                .compare_exchange(0, STARTING, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
            {
                return;
            }
            let spawned = std::thread::Builder::new()
                .name("inventory-hook".into())
                .spawn(|| {
                    // SAFETY: a low-level keyboard hook for every thread of the desktop, on
                    // this thread's message loop; `hook` lives for the whole program.
                    let handle = unsafe {
                        SetWindowsHookExW(
                            WH_KEYBOARD_LL,
                            Some(hook),
                            GetModuleHandleW(std::ptr::null()),
                            0,
                        )
                    };
                    if handle.is_null() {
                        let _ = THREAD.compare_exchange(
                            STARTING,
                            0,
                            Ordering::SeqCst,
                            Ordering::SeqCst,
                        );
                        log::warn!("could not observe the inventory key");
                        return;
                    }
                    // SAFETY: no arguments.
                    let id = unsafe { GetCurrentThreadId() };
                    // Stopped while starting: unhook right away.
                    if THREAD
                        .compare_exchange(STARTING, id, Ordering::SeqCst, Ordering::SeqCst)
                        .is_err()
                    {
                        // SAFETY: the handle this thread installed.
                        unsafe { UnhookWindowsHookEx(handle) };
                        return;
                    }
                    log::info!("observing the inventory key (passive)");
                    let mut mouse: HHOOK = std::ptr::null_mut();
                    // A request made while the thread started.
                    sync_clicks(&mut mouse);
                    // SAFETY: `MSG` is plain data; zeroed is a valid value.
                    let mut msg: MSG = unsafe { std::mem::zeroed() };
                    // SAFETY: `msg` is a valid out pointer; the loop ends on WM_QUIT (0) or
                    // an error (-1).
                    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
                        if msg.message == WM_SYNC_CLICKS {
                            sync_clicks(&mut mouse);
                        }
                    }
                    if !mouse.is_null() {
                        // SAFETY: the handle this thread installed.
                        unsafe { UnhookWindowsHookEx(mouse) };
                    }
                    // SAFETY: the handle this thread installed.
                    unsafe { UnhookWindowsHookEx(handle) };
                    log::info!("stopped observing the inventory key");
                });
            if let Err(e) = spawned {
                THREAD.store(0, Ordering::SeqCst);
                log::warn!("could not start the inventory key thread: {e}");
            }
        }

        pub fn unwatch() {
            KEY.store(0, Ordering::SeqCst);
            CLICKS.store(false, Ordering::SeqCst);
            let thread = THREAD.swap(0, Ordering::SeqCst);
            if thread != 0 && thread != STARTING {
                // SAFETY: posts WM_QUIT to the hook thread's queue; a gone thread fails.
                unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
            }
        }
    }
}
