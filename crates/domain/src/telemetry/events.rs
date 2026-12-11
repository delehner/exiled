//! The events usage and gameplay telemetry may send (change `usage-telemetry`).
//!
//! A strict allowlist by construction: every field is an enum, a bool or a bounded number.
//! There is no string field, so no event can carry free text (a path, a name, a prompt, an
//! error message, a zone name): what does not fit an enum is mapped to `Other` or dropped
//! before an event is made. `deny_unknown_fields` plus [`TelemetryEvent::validate`] (the
//! backend repeats both) refuse anything else. Text-to-enum mapping lives here too
//! ([`CharacterClass::from_log`], [`ItemCategory::from_item_class`],
//! [`CraftMethod::from_plan_id`]) so the text never leaves the function that reads it.

use serde::{Deserialize, Serialize};

use super::TelemetryDataType;

/// Highest level or area level a character can have.
pub const MAX_LEVEL: u8 = 100;
/// Highest act number accepted (campaign acts and interludes).
pub const MAX_ACT: u8 = 10;
/// Longest duration one event reports: one week, in seconds.
pub const MAX_SECS: u32 = 7 * 24 * 3600;
/// Highest passive node id accepted.
pub const MAX_NODE: u32 = 200_000;
/// Highest value of a numeric setting (percent).
pub const MAX_PCT: u16 = 1000;

/// Operating system family of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OsFamily {
    Windows,
    Linux,
    Macos,
    Other,
}

impl OsFamily {
    /// The family this build runs on.
    pub fn current() -> Self {
        match std::env::consts::OS {
            "windows" => Self::Windows,
            "linux" => Self::Linux,
            "macos" => Self::Macos,
            _ => Self::Other,
        }
    }
}

/// The overlay's views (`src/lib/nav.svelte.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppView {
    Price,
    Build,
    Guide,
    Upgrades,
    Craft,
    Agent,
    Filter,
    Wealth,
    Settings,
}

/// The global hotkeys (`hotkey::Action`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyAction {
    PriceCheck,
    ToggleOverlay,
    ClickThrough,
    VendorSearch,
}

/// What a player does in the item hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HubAction {
    CheckPrice,
    Listings,
    BuyCopyWhisper,
    OpenTrade,
}

/// Coarse item category of a craft (never the base type or the item).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemCategory {
    Weapon,
    Armour,
    Jewellery,
    Jewel,
    Waystone,
    Tablet,
    Other,
}

impl ItemCategory {
    /// Maps the game's item class text (`Rings`, `Body Armours`...) to a category; the text
    /// is not kept.
    pub fn from_item_class(class: &str) -> Self {
        let c = class.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| c.contains(w));
        if has(&["ring", "amulet", "belt"]) {
            Self::Jewellery
        } else if has(&["jewel"]) {
            Self::Jewel
        } else if has(&["waystone"]) {
            Self::Waystone
        } else if has(&["tablet"]) {
            Self::Tablet
        } else if has(&[
            "bow",
            "crossbow",
            "staff",
            "staves",
            "wand",
            "sceptre",
            "mace",
            "sword",
            "axe",
            "dagger",
            "claw",
            "spear",
            "flail",
            "quarterstaff",
            "talisman",
            "weapon",
        ]) {
            Self::Weapon
        } else if has(&[
            "armour", "helmet", "glove", "boot", "shield", "targe", "buckler", "focus", "quiver",
        ]) {
            Self::Armour
        } else {
            Self::Other
        }
    }
}

/// The craft strategy a plan was shown for (the prefix of the planner's option id).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CraftMethod {
    Policy,
    EssenceSpam,
    EssenceExaltOmens,
    TwoStageEssence,
    HighTierExalt,
    DesecrationFinish,
    FractureThenBuild,
    HinekoraSlams,
    FracturedFinish,
    BuyPartial,
    Other,
    /// No plan came out.
    None,
}

impl CraftMethod {
    /// `essence_spam:<id>` → [`CraftMethod::EssenceSpam`]; the id after the colon is dropped.
    pub fn from_plan_id(id: &str) -> Self {
        match id.split(':').next().unwrap_or("") {
            "policy" | "policy_fractured" => Self::Policy,
            "essence_spam" => Self::EssenceSpam,
            "essence_exalt_omens" => Self::EssenceExaltOmens,
            "two_stage_essence" => Self::TwoStageEssence,
            "high_tier_exalt" => Self::HighTierExalt,
            "desecration_finish" => Self::DesecrationFinish,
            "fracture_then_build" => Self::FractureThenBuild,
            "hinekora_slams" => Self::HinekoraSlams,
            "fractured_finish" => Self::FracturedFinish,
            "buy_partial" => Self::BuyPartial,
            _ => Self::Other,
        }
    }
}

/// How a craft plan request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CraftResult {
    Planned,
    Infeasible,
    TimedOut,
    Failed,
}

/// Where an imported build came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildSource {
    /// A pasted Path of Building export code.
    PobCode,
    /// A link.
    Link,
    Other,
}

/// A step of the guided gear capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureStep {
    Started,
    SlotCaptured,
    Skipped,
    Redone,
    Finished,
    Cancelled,
}

/// An error the overlay showed, as a code (never its message).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    PriceLookup,
    TradeSearch,
    RateLimited,
    ItemParse,
    BuildImport,
    CraftPlan,
    FilterSave,
    UpdateCheck,
    Assistant,
    Other,
}

/// The languages of the overlay (`UI_LANGUAGES`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UiLanguage {
    #[serde(rename = "en")]
    En,
    #[serde(rename = "es")]
    Es,
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "ru")]
    Ru,
    #[serde(rename = "ja")]
    Ja,
    #[serde(rename = "ko")]
    Ko,
    #[serde(rename = "zh-CN")]
    ZhCn,
}

/// The settings whose changes are reported. Never a path, a key, a name or a hotkey string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingKey {
    TradeEnabled,
    LogEnabled,
    CopyItem,
    HotkeyCheckPrice,
    HotkeyShowListings,
    HotkeyOpenCraft,
    HotkeyUpdateWealth,
    WealthAddStacks,
    VendorHotkey,
    AssistantTrade,
    AssistantShareProgress,
    LauncherEnabled,
    TradeRangePct,
    UiScalePct,
    TextSizePct,
    UiLanguage,
}

/// The value of a changed setting: a bool, a percent or a language, never text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingValue {
    Bool(bool),
    Pct(u16),
    Language(UiLanguage),
}

impl SettingKey {
    fn accepts(self, value: SettingValue) -> bool {
        match (self, value) {
            (Self::TradeRangePct | Self::UiScalePct | Self::TextSizePct, SettingValue::Pct(p)) => {
                p <= MAX_PCT
            }
            (Self::UiLanguage, SettingValue::Language(_)) => true,
            (Self::UiLanguage | Self::TradeRangePct | Self::UiScalePct | Self::TextSizePct, _) => {
                false
            }
            (_, SettingValue::Bool(_)) => true,
            _ => false,
        }
    }
}

/// A character class or ascendancy, as the log names it. Anything else is `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CharacterClass {
    Warrior,
    Titan,
    Warbringer,
    SmithOfKitava,
    Mercenary,
    WitchHunter,
    GemlingLegionnaire,
    Tactician,
    Monk,
    Invoker,
    AcolyteOfChayula,
    MartialArtist,
    Ranger,
    Deadeye,
    Pathfinder,
    Huntress,
    Amazon,
    Ritualist,
    SpiritWalker,
    Sorceress,
    Stormweaver,
    Chronomancer,
    DiscipleOfVarashta,
    Witch,
    Infernalist,
    BloodMage,
    Lich,
    Druid,
    Oracle,
    Shaman,
    Duelist,
    Knight,
    MasterAtArms,
    Shadow,
    Assassin,
    Infiltrator,
    /// A class this build does not know yet (a new class or ascendancy): never an error.
    Other,
}

impl CharacterClass {
    /// Maps the class text of a log line (`Witch Hunter`, `Smith of Kitava`...) to the enum,
    /// ignoring case, spaces and punctuation. The text is not kept.
    pub fn from_log(class: &str) -> Self {
        let key: String = class
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect();
        match key.as_str() {
            "warrior" => Self::Warrior,
            "titan" => Self::Titan,
            "warbringer" => Self::Warbringer,
            "smithofkitava" => Self::SmithOfKitava,
            "mercenary" => Self::Mercenary,
            "witchhunter" | "witchunter" => Self::WitchHunter,
            "gemlinglegionnaire" => Self::GemlingLegionnaire,
            "tactician" => Self::Tactician,
            "monk" => Self::Monk,
            "invoker" => Self::Invoker,
            "acolyteofchayula" => Self::AcolyteOfChayula,
            "ranger" => Self::Ranger,
            "deadeye" => Self::Deadeye,
            "pathfinder" => Self::Pathfinder,
            "huntress" => Self::Huntress,
            "amazon" => Self::Amazon,
            "ritualist" => Self::Ritualist,
            "sorceress" => Self::Sorceress,
            "stormweaver" => Self::Stormweaver,
            "chronomancer" => Self::Chronomancer,
            "discipleofvarashta" => Self::DiscipleOfVarashta,
            "witch" => Self::Witch,
            "infernalist" => Self::Infernalist,
            "bloodmage" => Self::BloodMage,
            "lich" => Self::Lich,
            "druid" => Self::Druid,
            "oracle" => Self::Oracle,
            "shaman" => Self::Shaman,
            "spiritwalker" => Self::SpiritWalker,
            "martialartist" => Self::MartialArtist,
            "duelist" => Self::Duelist,
            "knight" => Self::Knight,
            "masteratarms" => Self::MasterAtArms,
            "shadow" => Self::Shadow,
            "assassin" => Self::Assassin,
            "infiltrator" => Self::Infiltrator,
            _ => Self::Other,
        }
    }
}

/// One thing that happened, as sent. Usage variants first, then gameplay ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum TelemetryEvent {
    // App usage (`TelemetryDataType::AppUsage`).
    AppStarted {
        os: OsFamily,
    },
    AppStopped {
        session_secs: u32,
    },
    ViewOpened {
        view: AppView,
    },
    ViewTime {
        view: AppView,
        secs: u32,
    },
    HotkeyUsed {
        action: HotkeyAction,
    },
    HubAction {
        action: HubAction,
    },
    CraftPlanned {
        category: ItemCategory,
        target_size: u8,
        groups: u8,
        method: CraftMethod,
        result: CraftResult,
    },
    BuildImported {
        source: BuildSource,
    },
    CaptureStep {
        step: CaptureStep,
    },
    FilterGenerated,
    FilterSaved,
    SettingChanged {
        key: SettingKey,
        value: SettingValue,
    },
    ErrorShown {
        code: ErrorCode,
    },
    AssistantUsed {
        turns: u16,
    },
    // Gameplay from `Client.txt` (`TelemetryDataType::Gameplay`).
    LevelUp {
        level: u8,
        class: CharacterClass,
    },
    ZoneEntered {
        area_level: Option<u8>,
        act: Option<u8>,
    },
    ActTime {
        act: u8,
        secs: u32,
    },
    Deaths {
        count: u16,
    },
    PassiveAllocated {
        node: u32,
    },
    SessionEnded {
        secs: u32,
    },
}

impl TelemetryEvent {
    /// The consent that lets this event be queued and sent.
    pub fn data_type(&self) -> TelemetryDataType {
        match self {
            Self::LevelUp { .. }
            | Self::ZoneEntered { .. }
            | Self::ActTime { .. }
            | Self::Deaths { .. }
            | Self::PassiveAllocated { .. }
            | Self::SessionEnded { .. } => TelemetryDataType::Gameplay,
            _ => TelemetryDataType::AppUsage,
        }
    }

    /// Events frequent enough to be sampled once a session is under way ([`Sampler`]).
    pub fn is_high_frequency(&self) -> bool {
        matches!(
            self,
            Self::HotkeyUsed { .. } | Self::HubAction { .. } | Self::PassiveAllocated { .. }
        )
    }

    /// Ranges the enums cannot express. The backend checks the same.
    pub fn validate(&self) -> Result<(), &'static str> {
        let secs_ok = |s: u32| s <= MAX_SECS;
        let level_ok = |l: u8| (1..=MAX_LEVEL).contains(&l);
        let act_ok = |a: u8| (1..=MAX_ACT).contains(&a);
        let ok = match *self {
            Self::AppStopped { session_secs } => secs_ok(session_secs),
            Self::ViewTime { secs, .. } => secs_ok(secs),
            Self::CraftPlanned {
                target_size,
                groups,
                ..
            } => (1..=30).contains(&target_size) && groups <= 30,
            Self::SettingChanged { key, value } => key.accepts(value),
            Self::AssistantUsed { turns } => (1..=1000).contains(&turns),
            Self::LevelUp { level, .. } => level_ok(level),
            Self::ZoneEntered { area_level, act } => {
                area_level.is_none_or(level_ok) && act.is_none_or(act_ok)
            }
            Self::ActTime { act, secs } => act_ok(act) && secs_ok(secs),
            Self::Deaths { count } => (1..=10_000).contains(&count),
            Self::PassiveAllocated { node } => (1..=MAX_NODE).contains(&node),
            Self::SessionEnded { secs } => secs_ok(secs),
            _ => true,
        };
        if ok {
            Ok(())
        } else {
            Err("value out of range")
        }
    }

    /// Events a view of the overlay may send through the `telemetry_event` command: usage
    /// only. Gameplay comes from the game log reader, never from the UI.
    pub fn from_ui(&self) -> bool {
        self.data_type() == TelemetryDataType::AppUsage
            && !matches!(
                self,
                Self::AppStarted { .. }
                    | Self::AppStopped { .. }
                    | Self::ViewOpened { .. }
                    | Self::ViewTime { .. }
                    | Self::HotkeyUsed { .. }
            )
    }
}

/// An event with when it happened. Gameplay events name their character by a random
/// per-character UUID; usage events never carry one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventRecord {
    /// Unix seconds.
    pub at: u64,
    /// How many occurrences this one stands for (1, or more after sampling).
    pub weight: u16,
    /// Random UUID of the character (`xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx`), kept locally;
    /// never the name. Only on gameplay events.
    pub character: Option<String>,
    pub event: TelemetryEvent,
}

/// Highest sampling weight.
pub const MAX_WEIGHT: u16 = 1000;

impl EventRecord {
    /// Shape rules every sender and the backend share: valid event, a character on
    /// gameplay events only (and only a UUID), a weight in range.
    pub fn validate(&self) -> Result<(), &'static str> {
        self.event.validate()?;
        match (self.event.data_type(), &self.character) {
            (TelemetryDataType::Gameplay, Some(id)) if valid_uuid(id) => {}
            (TelemetryDataType::Gameplay, _) => return Err("gameplay needs a character uuid"),
            (_, None) => {}
            (_, Some(_)) => return Err("usage events carry no character"),
        }
        if !(1..=MAX_WEIGHT).contains(&self.weight) {
            return Err("bad weight");
        }
        Ok(())
    }
}

/// `true` for a lowercase UUID v4 as the app makes them.
pub fn valid_uuid(id: &str) -> bool {
    let b = id.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            14 => *c == b'4',
            19 => matches!(c, b'8' | b'9' | b'a' | b'b'),
            _ => matches!(c, b'0'..=b'9' | b'a'..=b'f'),
        })
}

/// Keeps every high-frequency event while a session starts, then one in `every`, each
/// kept one standing for the ones skipped (its weight). Deterministic, so it is tested
/// without randomness; a new session starts over.
#[derive(Debug, Clone)]
pub struct Sampler {
    free: u32,
    every: u32,
    seen: std::collections::HashMap<std::mem::Discriminant<TelemetryEvent>, u32>,
}

impl Sampler {
    pub fn new(free: u32, every: u32) -> Self {
        Self {
            free,
            every: every.max(1),
            seen: std::collections::HashMap::new(),
        }
    }

    /// The weight to send the event with, or `None` to skip it.
    pub fn weight(&mut self, event: &TelemetryEvent) -> Option<u16> {
        if !event.is_high_frequency() {
            return Some(1);
        }
        let n = self.seen.entry(std::mem::discriminant(event)).or_insert(0);
        *n += 1;
        if *n <= self.free {
            Some(1)
        } else if (*n - self.free).is_multiple_of(self.every) {
            Some(
                u16::try_from(self.every)
                    .unwrap_or(MAX_WEIGHT)
                    .min(MAX_WEIGHT),
            )
        } else {
            None
        }
    }
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new(50, 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_enums_and_numbers_only() {
        let e = TelemetryEvent::SettingChanged {
            key: SettingKey::UiLanguage,
            value: SettingValue::Language(UiLanguage::PtBr),
        };
        let json = serde_json::to_string(&e).unwrap();
        assert_eq!(
            json,
            r#"{"type":"setting_changed","key":"ui_language","value":{"language":"pt-BR"}}"#
        );
        assert_eq!(serde_json::from_str::<TelemetryEvent>(&json).unwrap(), e);
    }

    #[test]
    fn the_allowlist_rejects_text() {
        for bad in [
            r#"{"type":"view_opened","view":"C:\\Users\\Denilson\\Documents"}"#,
            r#"{"type":"error_shown","code":"could not open C:\\x"}"#,
            r#"{"type":"view_opened","view":"price","path":"x"}"#,
            r#"{"type":"zone_entered","area_level":10,"act":1,"zone":"Clearfell"}"#,
            r#"{"type":"level_up","level":5,"class":"Test_Char"}"#,
            r#"{"type":"assistant_used","turns":2,"prompt":"hi"}"#,
            r#"{"type":"setting_changed","key":"log_path","value":{"bool":true}}"#,
            r#"{"type":"setting_changed","key":"ui_language","value":{"language":"Klingon"}}"#,
            r#"{"type":"free_text","text":"hello"}"#,
        ] {
            assert!(
                serde_json::from_str::<TelemetryEvent>(bad).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn text_maps_to_enums_and_is_dropped() {
        assert_eq!(
            CharacterClass::from_log("Witch Hunter"),
            CharacterClass::WitchHunter
        );
        assert_eq!(
            CharacterClass::from_log("smith of kitava"),
            CharacterClass::SmithOfKitava
        );
        assert_eq!(
            CharacterClass::from_log("Denilson_The_Great"),
            CharacterClass::Other
        );
        // PoE 2 1.0 classes, with either spelling of Master at Arms.
        for (text, class) in [
            ("Duelist", CharacterClass::Duelist),
            ("Master-at-Arms", CharacterClass::MasterAtArms),
            ("Master at Arms", CharacterClass::MasterAtArms),
            ("Knight", CharacterClass::Knight),
            ("Shadow", CharacterClass::Shadow),
            ("Assassin", CharacterClass::Assassin),
            ("Infiltrator", CharacterClass::Infiltrator),
            ("Spirit Walker", CharacterClass::SpiritWalker),
            ("Martial Artist", CharacterClass::MartialArtist),
        ] {
            assert_eq!(CharacterClass::from_log(text), class, "{text}");
        }
        // A class newer than this build still serializes (as `other`).
        let event = TelemetryEvent::LevelUp {
            level: 3,
            class: CharacterClass::from_log("Some Future Class"),
        };
        assert!(serde_json::to_string(&event).unwrap().contains("\"other\""));
        for text in ["Tower Shields", "Crest Shields", "Targes"] {
            assert_eq!(
                ItemCategory::from_item_class(text),
                ItemCategory::Armour,
                "{text}"
            );
        }
        assert_eq!(
            ItemCategory::from_item_class("Body Armours"),
            ItemCategory::Armour
        );
        assert_eq!(
            ItemCategory::from_item_class("Rings"),
            ItemCategory::Jewellery
        );
        assert_eq!(
            ItemCategory::from_item_class("My secret"),
            ItemCategory::Other
        );
        assert_eq!(
            CraftMethod::from_plan_id("essence_spam:greater"),
            CraftMethod::EssenceSpam
        );
        assert_eq!(CraftMethod::from_plan_id("policy"), CraftMethod::Policy);
        assert_eq!(CraftMethod::from_plan_id("weird:x"), CraftMethod::Other);
    }

    #[test]
    fn ranges_and_pairs_are_checked() {
        let ok = |e: TelemetryEvent| e.validate().is_ok();
        assert!(ok(TelemetryEvent::LevelUp {
            level: 100,
            class: CharacterClass::Monk
        }));
        assert!(!ok(TelemetryEvent::LevelUp {
            level: 0,
            class: CharacterClass::Monk
        }));
        assert!(!ok(TelemetryEvent::LevelUp {
            level: 101,
            class: CharacterClass::Monk
        }));
        assert!(!ok(TelemetryEvent::ViewTime {
            view: AppView::Price,
            secs: MAX_SECS + 1
        }));
        assert!(!ok(TelemetryEvent::PassiveAllocated { node: 0 }));
        assert!(ok(TelemetryEvent::SettingChanged {
            key: SettingKey::LogEnabled,
            value: SettingValue::Bool(true)
        }));
        // A bool key with a percent, a percent key with a bool.
        assert!(!ok(TelemetryEvent::SettingChanged {
            key: SettingKey::LogEnabled,
            value: SettingValue::Pct(1)
        }));
        assert!(!ok(TelemetryEvent::SettingChanged {
            key: SettingKey::TextSizePct,
            value: SettingValue::Bool(true)
        }));
    }

    #[test]
    fn consent_type_and_who_may_send() {
        let level = TelemetryEvent::LevelUp {
            level: 2,
            class: CharacterClass::Monk,
        };
        assert_eq!(level.data_type(), TelemetryDataType::Gameplay);
        assert!(!level.from_ui(), "the UI never sends gameplay");
        let hub = TelemetryEvent::HubAction {
            action: HubAction::OpenTrade,
        };
        assert_eq!(hub.data_type(), TelemetryDataType::AppUsage);
        assert!(hub.from_ui());
        assert!(
            !TelemetryEvent::ViewTime {
                view: AppView::Craft,
                secs: 3
            }
            .from_ui()
        );
    }

    #[test]
    fn a_character_is_a_uuid_on_gameplay_events_only() {
        let uuid = "123e4567-e89b-42d3-a456-426614174000";
        assert!(valid_uuid(uuid));
        assert!(!valid_uuid("Test_Char"));
        assert!(!valid_uuid("123E4567-E89B-42D3-A456-426614174000"));
        let rec = |character: Option<&str>, event| EventRecord {
            at: 1,
            weight: 1,
            character: character.map(Into::into),
            event,
        };
        let level = TelemetryEvent::LevelUp {
            level: 5,
            class: CharacterClass::Monk,
        };
        assert!(rec(Some(uuid), level).validate().is_ok());
        assert!(rec(None, level).validate().is_err());
        assert!(rec(Some("Test_Char"), level).validate().is_err());
        let usage = TelemetryEvent::FilterSaved;
        assert!(rec(None, usage).validate().is_ok());
        assert!(rec(Some(uuid), usage).validate().is_err());
    }

    #[test]
    fn sampling_keeps_the_start_then_one_in_ten_with_weight() {
        let mut s = Sampler::new(2, 10);
        let hk = TelemetryEvent::HotkeyUsed {
            action: HotkeyAction::PriceCheck,
        };
        assert_eq!(s.weight(&hk), Some(1));
        assert_eq!(s.weight(&hk), Some(1));
        let kept: Vec<_> = (0..30).filter_map(|_| s.weight(&hk)).collect();
        assert_eq!(kept, vec![10, 10, 10]);
        // Other events are never sampled.
        assert_eq!(s.weight(&TelemetryEvent::FilterSaved), Some(1));
    }
}
