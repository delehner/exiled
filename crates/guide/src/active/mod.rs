//! The active guide (change `active-guide`): reads what the game log already shows (zone
//! entered, level up, passive allocated, login) and decides which short prompt the mini HUD
//! shows, without the overlay. Pure Rust and deterministic: the caller passes the time in
//! seconds, so the event → prompt mapping is tested with synthetic log lines.
//!
//! - Zone entry: the zone's step of the campaign route ([`data::campaign`]): the first
//!   objective, the waypoint, the next zone. A town says where to go next.
//! - Level up: the passive point and the build's gems at that level.
//! - Reminders: an ascendancy trial now open (`trials` of the data, while the class is
//!   still a base class), a quest reward waiting in town, an optional zone skipped, the
//!   waypoint of a zone the player comes back through, and, only while idle in town, what
//!   is still pending (passive points, rewards, the trial).
//! - Endgame: the notes of a map ([`data::maps`]) and a one-line reminder for content
//!   areas (Breach, Delirium, Expedition, Ritual, Abyss, trials, citadels, pinnacles).
//!
//! What the log cannot say is never claimed: the log has no waypoint or quest lines, so
//! the route only tracks progress (a zone is behind once the player went past it), a to-do
//! is checked off only by the player or a live log line (change `guide-window`), and the
//! waypoint reminder is a question. An unknown area shows nothing. Lines of the
//! backfill (history read when the watcher starts) update the state but never prompt. A
//! cooldown, started when the HUD shows a prompt ([`ActiveGuide::shown`]), keeps the same
//! prompt from coming back, and reminders share one cooldown.

pub mod data;
mod queue;
mod screen;

use std::collections::{BTreeMap, HashMap, HashSet};

use domain::{GemAction, GuideStep, GuideStepKind};
use serde::Serialize;

pub use data::{Gift, Highlight, HighlightKind, Layout, Mechanic, Task, normalize};
pub use queue::Queue;
pub use screen::{Pump, PumpGate, Step, step};

use data::{Campaign, Maps};

/// What the log said, as the guide needs it (the shell converts `log_watcher::Event`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// `: You have entered <area>.`
    Zone(String),
    /// `: <name> (<class>) is now level <n>`; the name is not kept.
    Level { level: u32, class: String },
    /// A passive point spent (`Successfully allocated passive skill ...`).
    Allocated,
    /// A passive point refunded.
    Unallocated,
    /// The client went to the login server: another character may be playing.
    Login,
    /// A line an NPC or a boss said (`log_watcher::Event::NpcLine`, change `guide-window`):
    /// compared with the place's `done_when` patterns, never kept.
    Npc { speaker: String, text: String },
    /// Another system message (`log_watcher::Event::SystemLine`): compared, never kept.
    System(String),
}

/// The highlights the player ticked or unticked and the ones the log completed, by id (ids
/// name their place, so this is per zone): what is kept per character (change
/// `guide-window`, [`MarkStore`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HighlightMarks {
    /// An explicit choice wins over the log.
    pub ticked: Vec<(String, bool)>,
    /// Completed by a log line (`done_when`).
    pub logged: Vec<String>,
    /// Zones the player marked done with ✓, by area (this character's only).
    pub zones: Vec<String>,
}

/// What changed in a character's marks since a baseline ([`HighlightMarks::since`]): the
/// marks made while the character was only recognized by its zone (change
/// `auto-reconfirm-character`), moved to the right character when the log shows another one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarksDelta {
    /// Highlight id → its tick now (`None`: the tick was removed).
    ticked: Vec<(String, Option<bool>)>,
    /// Highlight id → completed by the log now (`false`: no longer).
    logged: Vec<(String, bool)>,
    /// Area → marked done now (`false`: unmarked).
    zones: Vec<(String, bool)>,
}

impl MarksDelta {
    pub fn is_empty(&self) -> bool {
        self.ticked.is_empty() && self.logged.is_empty() && self.zones.is_empty()
    }

    /// Makes the same changes in `marks` (another character's).
    pub fn apply(&self, marks: &mut HighlightMarks) {
        for (id, now) in &self.ticked {
            marks.ticked.retain(|(i, _)| i != id);
            if let Some(done) = now {
                marks.ticked.push((id.clone(), *done));
            }
        }
        marks.ticked.sort();
        apply_set(&mut marks.logged, &self.logged);
        apply_set(&mut marks.zones, &self.zones);
    }
}

fn apply_set(set: &mut Vec<String>, changes: &[(String, bool)]) {
    for (item, present) in changes {
        set.retain(|i| i != item);
        if *present {
            set.push(item.clone());
        }
    }
    set.sort();
}

/// The items added (`true`) and removed (`false`) from `before` to `after`.
fn set_changes(before: &[String], after: &[String]) -> Vec<(String, bool)> {
    let added = after
        .iter()
        .filter(|i| !before.contains(i))
        .map(|i| (i.clone(), true));
    let removed = before
        .iter()
        .filter(|i| !after.contains(i))
        .map(|i| (i.clone(), false));
    added.chain(removed).collect()
}

impl HighlightMarks {
    /// What changed from `baseline` to these marks.
    pub fn since(&self, baseline: &HighlightMarks) -> MarksDelta {
        let tick = |marks: &HighlightMarks, id: &str| {
            marks.ticked.iter().find(|(i, _)| i == id).map(|(_, d)| *d)
        };
        let mut ids: Vec<&String> = self
            .ticked
            .iter()
            .chain(&baseline.ticked)
            .map(|(i, _)| i)
            .collect();
        ids.sort();
        ids.dedup();
        let ticked = ids
            .into_iter()
            .filter_map(|id| {
                let now = tick(self, id);
                (now != tick(baseline, id)).then(|| (id.clone(), now))
            })
            .collect();
        MarksDelta {
            ticked,
            logged: set_changes(&baseline.logged, &self.logged),
            zones: set_changes(&baseline.zones, &self.zones),
        }
    }
}

/// Where the highlight marks of each character are kept (the shell's file now; the
/// character profiles can plug in their own). `character`: a stable id of the character
/// playing (never sent anywhere).
pub trait MarkStore {
    fn load(&self, character: &str) -> HighlightMarks;
    fn save(&mut self, character: &str, marks: &HighlightMarks);
}

/// A [`MarkStore`] in memory (tests, and no character known yet).
#[derive(Debug, Default)]
pub struct MemoryMarks(HashMap<String, HighlightMarks>);

impl MarkStore for MemoryMarks {
    fn load(&self, character: &str) -> HighlightMarks {
        self.0.get(character).cloned().unwrap_or_default()
    }

    fn save(&mut self, character: &str, marks: &HighlightMarks) {
        self.0.insert(character.to_string(), marks.clone());
    }
}

/// The player's settings for the active guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub zone: bool,
    pub level: bool,
    pub reminders: bool,
    pub maps: bool,
    /// The same prompt does not come back for this long; reminders share it.
    pub cooldown_secs: u64,
    /// Time in town without a zone change before an idle reminder.
    pub idle_secs: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            zone: true,
            level: true,
            reminders: true,
            maps: true,
            cooldown_secs: DEFAULT_COOLDOWN_SECS,
            idle_secs: IDLE_SECS,
        }
    }
}

pub const DEFAULT_COOLDOWN_SECS: u64 = 90;
pub const MIN_COOLDOWN_SECS: u64 = 30;
pub const MAX_COOLDOWN_SECS: u64 = 900;
pub const IDLE_SECS: u64 = 120;

/// Which setting a prompt belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Zone,
    Level,
    Reminder,
    Map,
}

/// What a prompt says. The overlay words it in the player's language (one line; a map
/// note may take two).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Body {
    /// A campaign zone: its first objective, whether it has a waypoint, where to go next.
    Zone {
        area: String,
        act: u8,
        task: Option<Task>,
        waypoint: bool,
        next: Option<String>,
    },
    /// A town: the next zone of the route.
    Town { area: String, next: Option<String> },
    LevelUp {
        level: u32,
        /// Passive skill points from this level.
        points: u32,
        /// Gems the imported build adds at this level.
        gems: Vec<String>,
    },
    /// An ascendancy trial can be done.
    Trial { area: String },
    /// A quest reward waits in town.
    Reward { npc: String, gift: Option<Gift> },
    /// The player left `from` without the optional zone `side`.
    SkippedSide { from: String, side: String },
    /// The player left a zone they come back through: did they take its waypoint?
    Waypoint { area: String },
    /// Idle in town with passive points the log saw earned and not spent.
    Passives { points: u32 },
    /// Notes on an endgame map.
    Map {
        area: String,
        layout: Option<Layout>,
        boss: Option<String>,
        like: Option<String>,
        /// The tip per overlay language (`en` always).
        tip: BTreeMap<String, String>,
    },
    /// A content area's goal or risk.
    Content { area: String, mechanic: Mechanic },
}

/// One prompt for the mini HUD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Prompt {
    /// Same key = same prompt, for the cooldown and the queue.
    pub key: String,
    pub category: Category,
    /// "See in the guide" opens the overlay on the Guide tab.
    pub guide: bool,
    pub body: Body,
    /// A place's highlights (zone, town, map, content area), not done first, then by
    /// priority; empty for the other prompts. Refreshed each time the pill is shown.
    pub highlights: Vec<HighlightView>,
}

impl Prompt {
    pub fn new(key: String, category: Category, guide: bool, body: Body) -> Self {
        Self {
            key,
            category,
            guide,
            body,
            highlights: Vec::new(),
        }
    }

    /// The area a prompt about a place is about (zone, town, map, content area).
    pub fn place(&self) -> Option<&str> {
        match &self.body {
            Body::Zone { area, .. }
            | Body::Town { area, .. }
            | Body::Map { area, .. }
            | Body::Content { area, .. } => Some(area),
            _ => None,
        }
    }
}

/// One highlight of a place as the pill and the Guide tab show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HighlightView {
    pub id: String,
    pub kind: HighlightKind,
    pub priority: u8,
    /// Per overlay language (`en` always).
    pub text: BTreeMap<String, String>,
    /// Ticked by the player, or completed by a live log line (`done_when`); never
    /// inferred from the route (change `guide-window`).
    pub done: bool,
}

/// The place the player is in, with every highlight (the Guide tab's card).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlaceView {
    pub area: String,
    /// `zone`, `town`, `map` or `content`.
    pub kind: &'static str,
    pub highlights: Vec<HighlightView>,
}

/// One objective of a zone in the Guide tab, checked off from the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskView {
    pub task: Task,
    pub done: bool,
}

/// A zone of the current act in the Guide tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ZoneView {
    pub area: String,
    pub town: bool,
    pub side: bool,
    pub waypoint: bool,
    /// The player is here now.
    pub current: bool,
    /// Went past it (the route says its objectives are behind).
    pub done: bool,
    pub visited: bool,
    /// The player's ✓ on the zone (this character's; change `guide-window`).
    pub checked: bool,
    pub tasks: Vec<TaskView>,
    /// Its to-dos, each tickable from the Guide tab (change `guide-window`).
    pub highlights: Vec<HighlightView>,
}

/// The campaign as the Guide tab shows it: the act the player is in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CampaignView {
    pub act: Option<u8>,
    /// The area the log last named (also outside the campaign).
    pub area: Option<String>,
    pub zones: Vec<ZoneView>,
    /// Level and class from the log.
    pub level: Option<u32>,
    pub class: Option<String>,
    /// Passive points the log saw earned and not spent this session.
    pub passives_pending: u32,
    /// An ascendancy trial is open and the class has not ascended.
    pub trial: Option<String>,
    /// Prompts shown and still open, newest first.
    pub open: Vec<Prompt>,
    /// The zone, map or content area the player is in, with all its highlights.
    pub place: Option<PlaceView>,
    /// A confirmed character owns the marks: without one, the Guide tab shows the state
    /// but cannot check anything (it offers the character picker).
    pub character_known: bool,
}

/// Classes before ascending; the log writes the ascendancy instead once there is one.
const BASE_CLASSES: [&str; 12] = [
    "Warrior",
    "Ranger",
    "Huntress",
    "Mercenary",
    "Monk",
    "Sorceress",
    "Witch",
    "Druid",
    "Templar",
    "Shadow",
    "Marauder",
    "Duelist",
];

fn is_base_class(class: &str) -> bool {
    BASE_CLASSES.iter().any(|c| c.eq_ignore_ascii_case(class))
}

/// A town or hideout (idle reminders, rewards).
fn is_town(campaign: &Campaign, area: &str) -> bool {
    let n = normalize(area);
    campaign.find(area).is_some_and(|i| campaign.zone(i).town)
        || n.ends_with("hideout")
        || n == "ziggurat refuge"
}

/// The active guide's state for the character playing now.
#[derive(Debug)]
pub struct ActiveGuide {
    campaign: &'static Campaign,
    maps: &'static Maps,
    area: Option<String>,
    /// Campaign zone the player is in.
    zone: Option<usize>,
    /// When the player entered the current area.
    since: u64,
    visited: HashSet<usize>,
    /// Zones the player went past (entered a later zone of the route after them).
    done: HashSet<usize>,
    reminded_waypoint: HashSet<usize>,
    reminded_side: HashSet<usize>,
    /// Zones with a town reward the player visited and has not taken to town yet.
    rewards: Vec<usize>,
    level: Option<u32>,
    class: Option<String>,
    earned: u32,
    spent: u32,
    /// Prompt key → when it was last shown (for the cooldown).
    shown: HashMap<String, u64>,
    last_reminder: Option<u64>,
    /// Bumped on every zone entry and level-up: a dismissed prompt stays away until then,
    /// and a reminder about leaving a zone is relevant only until the next entry.
    epoch: u64,
    /// Prompt key → the epoch it was made in.
    born: HashMap<String, u64>,
    /// Keys the player dismissed (✕) in this epoch.
    dismissed: HashSet<String>,
    /// The place prompt the player brought back ([`ActiveGuide::reopen`], change
    /// `guide-window`): relevant while they stay in that place, even a zone marked done.
    reopened: Option<String>,
    /// Zones the player marked done (✓), kept by the shell across sessions.
    marked: HashSet<usize>,
    /// The trial reminder was marked done (until the next login).
    trial_ack: bool,
    /// Prompts shown and not yet done, dismissed or resolved (the Guide tab lists them).
    open: Vec<Prompt>,
    /// Highlights the player ticked (`true`) or unticked (`false`) in the Guide tab, by id;
    /// an explicit choice wins over what the log suggests. Kept like `marked`.
    ticked: HashMap<String, bool>,
    /// Highlights a log line completed (`done_when`, change `guide-window`). Kept like
    /// `ticked`.
    logged: HashSet<String>,
    /// The player entered the current place with a live line (this session, not the
    /// history read at start): only then can a log line complete its to-dos.
    entered_live: bool,
    /// The current place came from the history read at start (an app restart while the
    /// player stays in it): its guide window comes back once ([`ActiveGuide::resume`]),
    /// as it was before the restart. A live entry into another place or a login ends it.
    resume: bool,
    /// The shell knows whose marks these are (a confirmed active character): without one,
    /// nothing is ticked, completed or marked ✓. Off until the shell (or a test) says.
    owner_known: bool,
}

/// A player's click on a to-do or a zone ✓, from the Guide tab or the in-game window
/// (change `guide-window`): both go through [`click`], so both views show the same marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    Highlight { id: String, done: bool },
    Zone { area: String, done: bool },
}

/// Applies `click` to the guide (a no-op without a confirmed character) and returns the
/// pill on screen to redraw in place, if its to-dos changed. The caller saves
/// [`ActiveGuide::marks`] for the character and tells the Guide tab.
pub fn click(guide: &mut ActiveGuide, pump: &mut Pump, click: &Click) -> Option<(u64, Prompt)> {
    match click {
        Click::Highlight { id, done } => guide.tick_highlight(id, *done),
        Click::Zone { area, done } => {
            guide.set_zone_mark(area, *done);
        }
    }
    pump.refresh_current(guide)
}

/// Most prompts kept open for the Guide tab.
pub const MAX_OPEN: usize = 8;

impl Default for ActiveGuide {
    fn default() -> Self {
        Self::with_data(data::campaign(), data::maps())
    }
}

impl ActiveGuide {
    pub fn new() -> Self {
        Self::default()
    }

    /// A guide over other campaign data (the shipped maps): for tests and tools that add
    /// `done_when` patterns of their own.
    pub fn with_campaign(campaign: &'static Campaign) -> Self {
        Self::with_data(campaign, data::maps())
    }

    fn with_data(campaign: &'static Campaign, maps: &'static Maps) -> Self {
        Self {
            campaign,
            maps,
            area: None,
            zone: None,
            since: 0,
            visited: HashSet::new(),
            done: HashSet::new(),
            reminded_waypoint: HashSet::new(),
            reminded_side: HashSet::new(),
            rewards: Vec::new(),
            level: None,
            class: None,
            earned: 0,
            spent: 0,
            shown: HashMap::new(),
            last_reminder: None,
            epoch: 0,
            born: HashMap::new(),
            dismissed: HashSet::new(),
            reopened: None,
            marked: HashSet::new(),
            trial_ack: false,
            open: Vec::new(),
            ticked: HashMap::new(),
            logged: HashSet::new(),
            entered_live: false,
            resume: false,
            owner_known: false,
        }
    }

    /// Takes one log signal. `live`: a new line (not the backfill); only live lines prompt.
    /// `build`: the imported build's guide steps (for the gems at a level), empty without one.
    pub fn observe(
        &mut self,
        signal: &Signal,
        now: u64,
        live: bool,
        cfg: &Config,
        build: &[GuideStep],
    ) -> Vec<Prompt> {
        let mut out = Vec::new();
        match signal {
            Signal::Login => {
                // Nothing of the previous character carries over; the cooldowns stay, so a
                // relog does not repeat what was just shown.
                let shown = std::mem::take(&mut self.shown);
                let last_reminder = self.last_reminder;
                let marked = std::mem::take(&mut self.marked);
                let ticked = std::mem::take(&mut self.ticked);
                let logged = std::mem::take(&mut self.logged);
                let owner_known = self.owner_known;
                let epoch = self.epoch + 1;
                *self = Self::with_data(self.campaign, self.maps);
                self.shown = shown;
                self.last_reminder = last_reminder;
                self.marked = marked;
                self.ticked = ticked;
                self.logged = logged;
                self.owner_known = owner_known;
                self.epoch = epoch;
            }
            Signal::Allocated => self.spent = self.spent.saturating_add(1),
            Signal::Unallocated => self.spent = self.spent.saturating_sub(1),
            Signal::Level { level, class } => {
                let up = self.level.is_some_and(|l| *level > l);
                if up {
                    self.new_epoch();
                }
                let gained = self.level.map_or(0, |l| level.saturating_sub(l));
                self.level = Some(*level);
                self.class = Some(class.clone());
                if live {
                    self.complete(data::LogLine::Level(*level));
                }
                if up && live {
                    self.earned = self.earned.saturating_add(gained);
                    if cfg.level {
                        out.push(Prompt {
                            key: format!("level:{level}"),
                            category: Category::Level,
                            guide: true,
                            highlights: Vec::new(),
                            body: Body::LevelUp {
                                level: *level,
                                points: gained,
                                gems: gems_at(build, *level),
                            },
                        });
                    }
                }
            }
            Signal::Zone(area) => self.enter(area, now, live, cfg, &mut out),
            Signal::Npc { speaker, text } if live => {
                self.complete(data::LogLine::Npc { speaker, text });
            }
            Signal::System(text) if live => {
                self.complete(data::LogLine::System(text));
            }
            // The history read at start: it never completes a to-do.
            Signal::Npc { .. } | Signal::System(_) => {}
        }
        for p in &mut out {
            self.born.insert(p.key.clone(), self.epoch);
            self.refresh(p);
        }
        self.prune_open();
        if !live {
            return Vec::new();
        }
        // The cooldown starts when a prompt is shown (`shown`), not when it is made: one the
        // HUD never showed (dropped while it waited) may come back.
        out.retain(|p| self.allowed(p, now, cfg));
        out
    }

    /// The HUD showed `prompt` at `now`: its cooldown starts here (and, for a reminder, the
    /// reminders' shared one).
    pub fn shown(&mut self, prompt: &Prompt, now: u64) {
        self.mark(prompt, now);
        self.open.retain(|p| p.key != prompt.key);
        self.open.insert(0, prompt.clone());
        self.open.truncate(MAX_OPEN);
    }

    fn new_epoch(&mut self) {
        self.epoch += 1;
        self.dismissed.clear();
        self.reopened = None;
    }

    /// Whether `prompt` still asks for something: the log has not shown it done (zone left,
    /// point spent, trial done, place left) and the player did not mark or dismiss it.
    pub fn relevant(&self, prompt: &Prompt) -> bool {
        if self.dismissed.contains(&prompt.key) {
            return false;
        }
        let here = |area: &str| self.area.as_deref().map(normalize) == Some(normalize(area));
        // Brought back by the player: the place's prompt until they leave it.
        if self.reopened.as_deref() == Some(prompt.key.as_str()) {
            return prompt.place().is_some_and(here);
        }
        let same_epoch = self.born.get(&prompt.key) == Some(&self.epoch);
        match &prompt.body {
            // The zone the player is in, even one the route counts as gone past (a hub they
            // come back to): only ✓ ends it. A zone left is never relevant (the stale pill).
            Body::Zone { area, .. } => {
                here(area)
                    && self
                        .campaign
                        .find(area)
                        .is_some_and(|z| !self.marked.contains(&z))
            }
            Body::Town { area, .. } | Body::Map { area, .. } | Body::Content { area, .. } => {
                here(area)
            }
            Body::LevelUp { level, gems, .. } => {
                self.level == Some(*level) && (self.pending_passives() > 0 || !gems.is_empty())
            }
            Body::Trial { area } => self.open_trial() == Some(area.as_str()),
            Body::Reward { .. } => self
                .area
                .as_deref()
                .is_some_and(|a| is_town(self.campaign, a)),
            Body::SkippedSide { .. } | Body::Waypoint { .. } => same_epoch,
            Body::Passives { .. } => self.pending_passives() > 0,
        }
    }

    fn prune_open(&mut self) {
        let open = std::mem::take(&mut self.open);
        self.open = open.into_iter().filter(|p| self.relevant(p)).collect();
    }

    /// The prompts shown and still open, newest first (the Guide tab's list).
    pub fn open_prompts(&self) -> &[Prompt] {
        &self.open
    }

    /// ✓ "Done" on prompt `key`: a zone is marked done (kept by the shell, [`Self::marked`]),
    /// the trial and passive reminders are acknowledged, and the prompt closes. `false` when
    /// no open prompt has that key.
    pub fn mark_done(&mut self, key: &str) -> bool {
        let Some(i) = self.open.iter().position(|p| p.key == key) else {
            return false;
        };
        let prompt = self.open.remove(i);
        match &prompt.body {
            Body::Zone { area, .. } => {
                // Kept for the confirmed character only (none: the prompt just closes).
                if let Some(z) = self.campaign.find(area).filter(|_| self.owner_known) {
                    self.marked.insert(z);
                }
            }
            Body::Trial { .. } => self.trial_ack = true,
            Body::LevelUp { .. } | Body::Passives { .. } => self.spent = self.earned,
            _ => {}
        }
        self.dismissed.insert(prompt.key);
        true
    }

    /// ✕ "Dismiss" on prompt `key`: it closes and stays away until the next zone entry or
    /// level-up.
    pub fn dismiss(&mut self, key: &str) {
        self.open.retain(|p| p.key != key);
        self.dismissed.insert(key.to_string());
    }

    /// The zones the player marked done, by area (for the shell to keep).
    pub fn marked(&self) -> Vec<String> {
        let mut areas: Vec<String> = self
            .marked
            .iter()
            .map(|&z| self.campaign.zone(z).area.clone())
            .collect();
        areas.sort();
        areas
    }

    /// Restores the zones marked done (unknown areas are skipped).
    pub fn set_marked(&mut self, areas: &[String]) {
        self.marked = areas.iter().filter_map(|a| self.campaign.find(a)).collect();
    }

    fn is_done(&self, zone: usize) -> bool {
        self.done.contains(&zone) || self.marked.contains(&zone)
    }

    /// Called now and then (every few seconds): the idle-in-town reminder.
    pub fn tick(&mut self, now: u64, cfg: &Config) -> Option<Prompt> {
        if !cfg.reminders {
            return None;
        }
        let area = self.area.as_deref()?;
        if !is_town(self.campaign, area) || now.saturating_sub(self.since) < cfg.idle_secs {
            return None;
        }
        let body = if let Some(&z) = self.rewards.first() {
            reward_body(self.campaign, z)?
        } else if let Some(trial) = self.open_trial() {
            Body::Trial {
                area: trial.to_string(),
            }
        } else if self.pending_passives() > 0 {
            Body::Passives {
                points: self.pending_passives(),
            }
        } else {
            return None;
        };
        let prompt = Prompt {
            key: "idle".into(),
            category: Category::Reminder,
            guide: true,
            highlights: Vec::new(),
            body,
        };
        // Idle nudges are rarer: at least the idle time apart, whatever the cooldown.
        let gap = cfg.cooldown_secs.max(cfg.idle_secs);
        let cfg = Config {
            cooldown_secs: gap,
            ..*cfg
        };
        if !self.allowed(&prompt, now, &cfg) {
            return None;
        }
        Some(prompt)
    }

    /// The Guide tab's view of the act the player is in (or last was in).
    pub fn view(&self) -> CampaignView {
        let act = self
            .zone
            .or_else(|| self.last_zone())
            .map(|i| self.campaign.zone(i).act);
        let zones = match act {
            Some(act) => self
                .campaign
                .zones
                .iter()
                .enumerate()
                .filter(|(_, z)| z.act == act)
                .map(|(i, z)| {
                    let done = self.is_done(i);
                    ZoneView {
                        area: z.area.clone(),
                        town: z.town,
                        side: z.side,
                        waypoint: z.waypoint,
                        current: self.zone == Some(i),
                        done,
                        visited: self.visited.contains(&i),
                        checked: self.marked.contains(&i),
                        highlights: self.highlights_of(&z.area),
                        tasks: z
                            .tasks
                            .iter()
                            // A task is checked by the player's ✓ only, never inferred
                            // from the route (change `guide-window`).
                            .map(|t| TaskView {
                                task: t.clone(),
                                done: self.marked.contains(&i),
                            })
                            .collect(),
                    }
                })
                .collect(),
            None => Vec::new(),
        };
        CampaignView {
            act,
            area: self.area.clone(),
            zones,
            level: self.level,
            class: self.class.clone(),
            passives_pending: self.pending_passives(),
            trial: self.open_trial().map(str::to_string),
            open: self
                .open
                .iter()
                .cloned()
                .map(|mut p| {
                    self.refresh(&mut p);
                    p
                })
                .collect(),
            place: self.place(),
            character_known: self.owner_known,
        }
    }

    /// The area the log last named.
    pub fn area(&self) -> Option<&str> {
        self.area.as_deref()
    }

    /// Recomputes a place prompt's highlights (what is done changes after it was made).
    pub fn refresh(&self, prompt: &mut Prompt) {
        if let Some(area) = prompt.place() {
            prompt.highlights = self.highlights_of(area);
        }
    }

    /// The highlights of `area` (a campaign zone, a map or a content area): not done
    /// first, then by priority, then in data order.
    pub fn highlights_of(&self, area: &str) -> Vec<HighlightView> {
        let list = if let Some(z) = self.campaign.find(area) {
            &self.campaign.zone(z).highlights
        } else if let Some(m) = self.maps.map(area) {
            &m.highlights
        } else if let Some(c) = self.maps.content(area) {
            &c.highlights
        } else {
            return Vec::new();
        };
        let mut out: Vec<HighlightView> = list
            .iter()
            .map(|h| HighlightView {
                id: h.id.clone(),
                kind: h.kind,
                priority: h.priority,
                text: h.text.clone(),
                done: self.highlight_done(h),
            })
            .collect();
        out.sort_by_key(|h| (h.done, h.priority));
        out
    }

    /// A to-do is done only when the player ticked it or a live log line completed it
    /// (`done_when`, including a live entry into the next act for an act's last boss).
    /// Nothing else is inferred from the zones behind the player, the zones visited or the
    /// class: the history read at start (another run, another character, a zone order that
    /// differs from the data) must never strike this run's to-dos.
    fn highlight_done(&self, h: &Highlight) -> bool {
        if let Some(&done) = self.ticked.get(&h.id) {
            return done;
        }
        self.logged.contains(&h.id)
    }

    /// The place the player is in, for the Guide tab's card.
    fn place(&self) -> Option<PlaceView> {
        let area = self.area.as_deref()?;
        let kind = if let Some(z) = self.campaign.find(area) {
            if self.campaign.zone(z).town {
                "town"
            } else {
                "zone"
            }
        } else if self.maps.map(area).is_some() {
            "map"
        } else if self.maps.content(area).is_some() {
            "content"
        } else {
            return None;
        };
        let name = self
            .campaign
            .find(area)
            .map(|z| self.campaign.zone(z).area.clone())
            .or_else(|| self.maps.map(area).map(|m| m.area.clone()))
            .or_else(|| self.maps.content(area).map(|c| c.area.clone()))
            .unwrap_or_else(|| area.to_string());
        Some(PlaceView {
            area: name,
            kind,
            highlights: self.highlights_of(area),
        })
    }

    /// The highlights of the place the player is in whose `done_when` matches `line` are
    /// done (change `guide-window`); `true` when one was not done before. Only the current
    /// place: a line elsewhere completes nothing. The line itself is not kept.
    pub fn complete(&mut self, line: data::LogLine<'_>) -> bool {
        // Only a live line, in a place entered live, for a known character.
        if !self.entered_live || !self.owner_known {
            return false;
        }
        let Some(area) = self.area.as_deref() else {
            return false;
        };
        let list = if let Some(z) = self.campaign.find(area) {
            &self.campaign.zone(z).highlights
        } else if let Some(m) = self.maps.map(area) {
            &m.highlights
        } else if let Some(c) = self.maps.content(area) {
            &c.highlights
        } else {
            return false;
        };
        let mut changed = false;
        for h in list {
            if h.done_when.iter().any(|d| d.matches(line)) {
                changed |= self.logged.insert(h.id.clone());
            }
        }
        changed
    }

    /// The campaign to-dos a live entry into `area` completes (`done_when` `entered`).
    fn complete_by_entry(&mut self, area: &str) -> bool {
        let line = data::LogLine::Entered(area);
        let mut changed = false;
        for z in &self.campaign.zones {
            for h in &z.highlights {
                if h.done_when.iter().any(|d| d.matches(line)) {
                    changed |= self.logged.insert(h.id.clone());
                }
            }
        }
        changed
    }

    /// What is kept per character: the ticks and the log's completions.
    pub fn marks(&self) -> HighlightMarks {
        let mut logged: Vec<String> = self.logged.iter().cloned().collect();
        logged.sort();
        HighlightMarks {
            ticked: self.ticked(),
            logged,
            zones: self.marked(),
        }
    }

    /// Restores a character's marks (another character starts from theirs).
    pub fn set_marks(&mut self, marks: &HighlightMarks) {
        self.set_ticked(&marks.ticked);
        self.logged = marks.logged.iter().cloned().collect();
        self.set_marked(&marks.zones);
    }

    /// The player ticked (or unticked) highlight `id` in the Guide tab.
    pub fn tick_highlight(&mut self, id: &str, done: bool) {
        if self.owner_known {
            self.ticked.insert(id.to_string(), done);
        }
    }

    /// The player's ✓ on zone `area` from the Guide tab, set or cleared (any zone of the
    /// campaign, not only the current one). `false` without a known character or for an
    /// unknown area.
    pub fn set_zone_mark(&mut self, area: &str, done: bool) -> bool {
        let Some(z) = self.campaign.find(area).filter(|_| self.owner_known) else {
            return false;
        };
        let changed = if done {
            self.marked.insert(z)
        } else {
            self.marked.remove(&z)
        };
        if changed && done {
            // Done: its prompt closes, also one brought back by hand, and leaves the
            // Guide tab's open list.
            let key = format!("zone:{}", normalize(&self.campaign.zone(z).area));
            if self.reopened.as_deref() == Some(key.as_str()) {
                self.reopened = None;
            }
            self.prune_open();
        }
        changed
    }

    /// Whether a click can mark anything (a confirmed character owns the marks).
    pub fn owner_known(&self) -> bool {
        self.owner_known
    }

    /// Whether the shell knows whose marks these are (a confirmed active character).
    /// Without one, clicks and log lines mark nothing.
    pub fn set_owner_known(&mut self, known: bool) {
        self.owner_known = known;
    }

    /// The player's ticks and unticks, by id (for the shell to keep across restarts).
    pub fn ticked(&self) -> Vec<(String, bool)> {
        let mut ids: Vec<(String, bool)> = self
            .ticked
            .iter()
            .map(|(id, done)| (id.clone(), *done))
            .collect();
        ids.sort();
        ids
    }

    pub fn set_ticked(&mut self, ids: &[(String, bool)]) {
        self.ticked = ids.iter().cloned().collect();
    }

    fn last_zone(&self) -> Option<usize> {
        self.visited.iter().copied().max()
    }

    fn pending_passives(&self) -> u32 {
        self.earned.saturating_sub(self.spent)
    }

    /// The trial the character can do now: one whose zone was passed, while the class is
    /// still a base class.
    fn open_trial(&self) -> Option<&str> {
        let class = self.class.as_deref()?;
        if self.trial_ack || !is_base_class(class) {
            return None;
        }
        self.campaign
            .trials
            .iter()
            .find(|t| {
                self.campaign
                    .find(&t.after)
                    .is_some_and(|i| self.done.contains(&i))
            })
            .map(|t| t.area.as_str())
    }

    fn enter(&mut self, area: &str, now: u64, live: bool, cfg: &Config, out: &mut Vec<Prompt>) {
        let same = self.area.as_deref().map(normalize) == Some(normalize(area));
        if same {
            self.entered_live |= live;
            return;
        }
        // Entering a zone live may prove a silent boss killed (`done_when` `entered`: an
        // act's last boss, as the next act opens only after it), whatever the way there.
        if live && self.owner_known {
            self.complete_by_entry(area);
        }
        self.entered_live = live;
        self.resume = !live;
        self.new_epoch();
        let previous = self.zone;
        let entering = self.campaign.find(area);
        self.area = Some(area.trim().to_string());
        self.since = now;
        self.zone = entering;

        if let Some(to) = entering {
            self.mark_progress(previous, to);
            if let Some(from) = previous {
                self.leave_reminders(from, to, cfg, out);
            }
            self.visited.insert(to);
            let zone = self.campaign.zone(to);
            // Only zones seen live: a reward of the backfill's history may be long taken.
            if live
                && zone.tasks.iter().any(|t| matches!(t, Task::Reward { .. }))
                && !self.rewards.contains(&to)
            {
                self.rewards.push(to);
            }
            if zone.town {
                self.town_prompts(to, cfg, out);
            } else if cfg.zone && !self.marked.contains(&to) {
                out.push(zone_prompt(self.campaign, to));
            }
            return;
        }
        if is_town(self.campaign, area) {
            // A hideout: rewards can be taken from the act's town only, so nothing to say.
            return;
        }
        if !cfg.maps {
            return;
        }
        out.extend(map_prompt(self.maps, area));
    }

    /// Zones behind the player: in an ordered act, every route zone before the one entered;
    /// in a free act (or across acts), the zone left when its `next` is entered.
    fn mark_progress(&mut self, previous: Option<usize>, to: usize) {
        let c = self.campaign;
        let zone = c.zone(to);
        if let Some(from) = previous {
            let left = c.zone(from);
            if left.next.as_deref().and_then(|n| c.find(n)) == Some(to) || (left.side && zone.town)
            {
                self.done.insert(from);
            }
        }
        if zone.side || zone.town || c.free_acts.contains(&zone.act) {
            return;
        }
        for (i, z) in c.zones.iter().enumerate().take(to) {
            if z.act < zone.act || (z.act == zone.act && !z.side && !z.town) {
                self.done.insert(i);
            }
        }
    }

    fn leave_reminders(&mut self, from: usize, to: usize, cfg: &Config, out: &mut Vec<Prompt>) {
        if !cfg.reminders {
            return;
        }
        let c = self.campaign;
        let left = c.zone(from);
        let entered = c.zone(to);
        let forward = left.next.as_deref().and_then(|n| c.find(n)) == Some(to);
        if forward {
            for side in &left.sides {
                let Some(s) = c.find(side) else { continue };
                if !self.visited.contains(&s) && self.reminded_side.insert(s) {
                    out.push(Prompt {
                        key: format!("side:{}", normalize(side)),
                        category: Category::Reminder,
                        guide: true,
                        highlights: Vec::new(),
                        body: Body::SkippedSide {
                            from: left.area.clone(),
                            side: c.zone(s).area.clone(),
                        },
                    });
                }
            }
        }
        // Leaving a hub (the player comes back through it) for somewhere new.
        if left.hub
            && left.waypoint
            && !entered.town
            && !self.visited.contains(&to)
            && self.reminded_waypoint.insert(from)
        {
            out.push(Prompt {
                key: format!("waypoint:{}", normalize(&left.area)),
                category: Category::Reminder,
                guide: false,
                highlights: Vec::new(),
                body: Body::Waypoint {
                    area: left.area.clone(),
                },
            });
        }
    }

    fn town_prompts(&mut self, town: usize, cfg: &Config, out: &mut Vec<Prompt>) {
        let c = self.campaign;
        if cfg.reminders {
            for z in std::mem::take(&mut self.rewards) {
                if let Some(body) = reward_body(c, z) {
                    out.push(Prompt {
                        key: format!("reward:{}", normalize(&c.zone(z).area)),
                        category: Category::Reminder,
                        guide: true,
                        highlights: Vec::new(),
                        body,
                    });
                }
            }
            if let Some(trial) = self.open_trial() {
                out.push(Prompt {
                    key: format!("trial:{}", normalize(trial)),
                    category: Category::Reminder,
                    guide: true,
                    highlights: Vec::new(),
                    body: Body::Trial {
                        area: trial.to_string(),
                    },
                });
            }
        }
        if cfg.zone {
            out.push(self.town_prompt(town));
        }
    }

    fn town_prompt(&self, town: usize) -> Prompt {
        let next = self.next_zone(town);
        Prompt {
            key: format!(
                "town:{}",
                next.as_deref().map(normalize).unwrap_or_default()
            ),
            category: Category::Zone,
            highlights: Vec::new(),
            guide: true,
            body: Body::Town {
                area: self.campaign.zone(town).area.clone(),
                next,
            },
        }
    }

    /// The player asked for the guide of the place they are in (the zone guide hotkey, the
    /// tray or the Guide tab; change `guide-window`): its prompt, made again from what is
    /// known now, even when they closed it (✕ or ✓), its category is off or its cooldown
    /// runs. It stays relevant while they are in that place; a new zone works as before.
    /// `None` where the guide has nothing to show (a hideout, an unknown area, no zone yet).
    pub fn reopen(&mut self) -> Option<Prompt> {
        let area = self.area.clone()?;
        let mut prompt = match self.campaign.find(&area) {
            Some(z) if self.campaign.zone(z).town => self.town_prompt(z),
            Some(z) => zone_prompt(self.campaign, z),
            None => map_prompt(self.maps, &area)?,
        };
        self.dismissed.remove(&prompt.key);
        self.reopened = Some(prompt.key.clone());
        self.born.insert(prompt.key.clone(), self.epoch);
        self.refresh(&mut prompt);
        Some(prompt)
    }

    /// After an app restart (an update, a reinstall) the player is still in the place the
    /// history read at start put them in: that place's prompt, once, so the guide window
    /// comes back where it was without a zone change or the hotkey (change
    /// `guide-survives-restart`). Only for a confirmed character (else it waits for one:
    /// the window would show nobody's marks) and only a prompt the place shows on entry
    /// (its category on, a zone not marked done ✓). `None` otherwise; a live entry into
    /// another place or a login ends the wait.
    pub fn resume(&mut self, cfg: &Config) -> Option<Prompt> {
        if !self.resume || !self.owner_known {
            return None;
        }
        self.resume = false;
        let area = self.area.as_deref()?;
        let shows = match self.campaign.find(area) {
            Some(z) => cfg.zone && (self.campaign.zone(z).town || !self.marked.contains(&z)),
            // A hideout: nothing on entry, nothing now.
            None if is_town(self.campaign, area) => false,
            None => cfg.maps,
        };
        if !shows {
            return None;
        }
        self.reopen()
    }

    /// The place of the history is not where the player is now (the game was closed when
    /// it was read, or it closed): its window does not come back.
    pub fn cancel_resume(&mut self) {
        self.resume = false;
    }

    /// The first zone of the town's act the player has not gone past.
    fn next_zone(&self, town: usize) -> Option<String> {
        let act = self.campaign.zone(town).act;
        self.campaign
            .zones
            .iter()
            .enumerate()
            .find(|(i, z)| z.act == act && !z.town && !z.side && !self.is_done(*i))
            .map(|(_, z)| z.area.clone())
    }

    fn allowed(&self, p: &Prompt, now: u64, cfg: &Config) -> bool {
        if self.dismissed.contains(&p.key) {
            return false;
        }
        let cooldown = cfg.cooldown_secs;
        if self
            .shown
            .get(&p.key)
            .is_some_and(|&t| now.saturating_sub(t) < cooldown)
        {
            return false;
        }
        // Reminders share one cooldown; the town's rewards and trial come together.
        if p.category == Category::Reminder
            && p.key == "idle"
            && self
                .last_reminder
                .is_some_and(|t| now.saturating_sub(t) < cooldown)
        {
            return false;
        }
        true
    }

    fn mark(&mut self, p: &Prompt, now: u64) {
        self.shown.insert(p.key.clone(), now);
        if p.category == Category::Reminder {
            self.last_reminder = Some(now);
        }
        // Keep the map small: forget what is long past any cooldown.
        if self.shown.len() > 256 {
            self.shown
                .retain(|_, t| now.saturating_sub(*t) < MAX_COOLDOWN_SECS);
        }
    }
}

/// The prompt of campaign zone `z` (not a town).
fn zone_prompt(campaign: &Campaign, z: usize) -> Prompt {
    let zone = campaign.zone(z);
    Prompt {
        key: format!("zone:{}", normalize(&zone.area)),
        category: Category::Zone,
        guide: true,
        highlights: Vec::new(),
        body: Body::Zone {
            area: zone.area.clone(),
            act: zone.act,
            task: zone.tasks.first().cloned(),
            waypoint: zone.waypoint,
            next: zone.next.clone(),
        },
    }
}

/// The prompt of an endgame map or content area, `None` for other areas.
fn map_prompt(maps: &Maps, area: &str) -> Option<Prompt> {
    if let Some(note) = maps.map(area) {
        return Some(Prompt {
            key: format!("map:{}", normalize(&note.area)),
            category: Category::Map,
            guide: false,
            highlights: Vec::new(),
            body: Body::Map {
                area: note.area.clone(),
                layout: note.layout,
                boss: note.boss.clone(),
                like: note.like.clone(),
                tip: note.tip.clone(),
            },
        });
    }
    let content = maps.content(area)?;
    Some(Prompt {
        key: format!("content:{}", normalize(&content.area)),
        category: Category::Map,
        guide: false,
        highlights: Vec::new(),
        body: Body::Content {
            area: content.area.clone(),
            mechanic: content.mechanic,
        },
    })
}

fn reward_body(c: &Campaign, zone: usize) -> Option<Body> {
    c.zone(zone).tasks.iter().find_map(|t| match t {
        Task::Reward { npc, gift } => Some(Body::Reward {
            npc: npc.clone(),
            gift: *gift,
        }),
        _ => None,
    })
}

/// The gems the build adds (or swaps in) at exactly `level`.
fn gems_at(build: &[GuideStep], level: u32) -> Vec<String> {
    let mut carried = 1;
    let mut gems = Vec::new();
    for step in build {
        if let Some(l) = step.level {
            carried = l;
        }
        if carried != level {
            continue;
        }
        if let GuideStepKind::Gem { name, action } = &step.kind
            && matches!(action, GemAction::Add | GemAction::Swap)
            && !gems.contains(name)
        {
            gems.push(name.clone());
        }
    }
    gems.truncate(3);
    gems
}

#[cfg(test)]
mod tests;
