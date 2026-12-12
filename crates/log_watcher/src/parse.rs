//! `Client.txt` line → [`Event`].
//!
//! A line looks like
//! `2026/11/29 18:23:45 123456789 cff94598 [INFO Client 12345] : Name (Class) is now level 2`:
//! a header ending in `]`, a space, then the message. Only the English client's wording is
//! recognised. System messages start with `": "`; chat messages start with the sender's
//! name or a channel prefix, so a player typing "X (Y) is now level 99" in chat is not
//! taken for a level up.
//!
//! Formats come from community trackers, not from GGG; the fixtures are synthetic. See
//! `docs/install.md` (Game log) for what is read.

use serde::Serialize;

/// Something the game log reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    /// `: <name> (<class>) is now level <n>`.
    LevelUp {
        character: String,
        class: String,
        level: u32,
    },
    /// `: You have entered <area>.` or `[SCENE] Set Source [<area>]`.
    ZoneEntered { area: String },
    /// `Generating level <n> area "<id>" with seed <seed>`: the area level of the instance
    /// being entered.
    AreaGenerated { area_level: u32, area_id: String },
    /// `Async connecting to <host>.login.pathofexile2.com:<port>`: the client reached the
    /// login server, which it only does when logging in or going back to the character
    /// select screen (not on a zone change). The log never names the character picked
    /// afterwards, so whatever was known about the previous one is stale from here on.
    CharacterSelect,
    /// `***** LOG FILE OPENING *****`: the game client started (a new session; whoever
    /// played before is unknown until the player picks or the log names a character).
    ClientOpened,
    /// `Successfully allocated passive skill id: <id>, name: <name>`: a passive of the
    /// character tree or of the atlas tree (the line does not say which) was allocated in
    /// this session. `at` is the log's own time stamp (`YYYY/MM/DD HH:MM:SS`, local time),
    /// empty when the line has none.
    PassiveAllocated {
        id: String,
        name: String,
        at: String,
    },
    /// `Successfully unallocated passive skill id: <id>, name: <name>`.
    PassiveUnallocated {
        id: String,
        name: String,
        at: String,
    },
    /// `: <name> has been slain.`: a character died. The log writes it for every player in
    /// the area, so the reader must compare `character` with the one that is playing.
    Death { character: String },
    /// `: <name> has joined the area.` / `: <name> has left the area.`: another player is
    /// (or was) in the area, so the session is not solo. Only a one-way tag of the name is
    /// kept ([`crate::player_tag`]): other players' names are never stored.
    OtherPlayer { tag: u64 },
    /// `<Speaker>: <text>` where the speaker's name has a space or a comma (`Count
    /// Geonor`, `Draven, the Eternal Praetor`): a line an NPC or a boss says (change
    /// `guide-window`). Player names have neither, and chat carries a channel prefix, so a
    /// player cannot produce it; single-word NPC names (`Renly`) are left out for that
    /// reason. Transient: the reader compares it with its own data and drops it; never
    /// stored, logged or sent.
    NpcLine { speaker: String, text: String },
    /// `: <text>`: any other system message of the game (a reward received, a quest
    /// update; change `guide-window`). Chat cannot produce it (chat lines never start with
    /// `": "`). It may name another player, so it is transient like [`Event::NpcLine`]:
    /// compared and dropped, never stored, logged or sent.
    SystemLine { text: String },
}

/// The longest NPC name and line text taken (longer lines are not dialogue we use).
const MAX_SPEAKER: usize = 60;
const MAX_TEXT: usize = 400;

/// Parses one line (with or without the trailing `\r\n`). `None` for lines that carry no
/// event.
pub fn parse_line(line: &str) -> Option<Event> {
    let line = line.trim_end_matches(['\r', '\n']);
    if log_opening(line) {
        return Some(Event::ClientOpened);
    }
    let message = message(line);
    if let Some(system) = message.strip_prefix(": ") {
        return level_up(system)
            .or_else(|| entered(system))
            .or_else(|| slain(system))
            .or_else(|| other_player(system))
            .or_else(|| system_line(system));
    }
    scene(message)
        .or_else(|| generating(message))
        .or_else(|| login_server(message))
        .or_else(|| passive(message, line))
        .or_else(|| npc_line(message))
}

/// Any other `: <text>` system line. A malformed copy of a known message (a level up, a
/// death, a player joining or leaving, a zone) is nothing, never a system line.
fn system_line(text: &str) -> Option<Event> {
    let text = text.trim();
    let known_shape = text.contains(" is now level ")
        || text.starts_with("You have entered")
        || text.contains("LOG FILE OPENING")
        || text.starts_with("Successfully allocated")
        || text.starts_with("Successfully unallocated")
        || ["has been slain", "has joined the area", "has left the area"]
            .iter()
            .any(|end| text.trim_end_matches('.').ends_with(end));
    (!known_shape
        && !text.is_empty()
        && text.chars().count() <= MAX_TEXT
        && !text.chars().any(char::is_control))
    .then(|| Event::SystemLine {
        text: text.to_owned(),
    })
}

/// `<Speaker>: <text>` said by an NPC: a speaker of words of letters (apostrophes and
/// hyphens inside), with a space or a comma, starting with a capital letter.
fn npc_line(message: &str) -> Option<Event> {
    // Other lines of the client's own (a malformed passive line, say) are not dialogue.
    if message.starts_with("Successfully ") {
        return None;
    }
    let (speaker, text) = message.split_once(": ")?;
    let words_ok = speaker
        .split([' ', ','])
        .filter(|w| !w.is_empty())
        .all(|w| {
            w.chars()
                .all(|c| c.is_alphabetic() || c == '\'' || c == '-')
        });
    let valid_speaker = speaker.chars().next().is_some_and(char::is_uppercase)
        && speaker.chars().count() <= MAX_SPEAKER
        && (speaker.contains(' ') || speaker.contains(','))
        && !speaker.contains("  ")
        && words_ok;
    let text = text.trim();
    let valid_text =
        !text.is_empty() && text.chars().count() <= MAX_TEXT && !text.chars().any(char::is_control);
    (valid_speaker && valid_text).then(|| Event::NpcLine {
        speaker: speaker.to_owned(),
        text: text.to_owned(),
    })
}

/// `Successfully (un)allocated passive skill id: <id>, name: <name>`. Chat lines carry
/// the sender's prefix before the message, so they never start with `Successfully`.
fn passive(message: &str, line: &str) -> Option<Event> {
    let (allocated, rest) =
        if let Some(r) = message.strip_prefix("Successfully allocated passive skill id: ") {
            (true, r)
        } else {
            (
                false,
                message.strip_prefix("Successfully unallocated passive skill id: ")?,
            )
        };
    let (id, name) = rest.split_once(", name: ")?;
    let valid_id = !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    // Names have words, digits and punctuation (and a trailing space now and then).
    let name = name.trim();
    let valid_name =
        !name.is_empty() && name.chars().count() <= 80 && !name.chars().any(char::is_control);
    if !valid_id || !valid_name {
        return None;
    }
    let (id, name, at) = (id.to_owned(), name.to_owned(), time_stamp(line));
    Some(if allocated {
        Event::PassiveAllocated { id, name, at }
    } else {
        Event::PassiveUnallocated { id, name, at }
    })
}

/// The `YYYY/MM/DD HH:MM:SS` the line starts with; empty when it has none.
pub(crate) fn time_stamp(line: &str) -> String {
    let Some(head) = line.get(..19) else {
        return String::new();
    };
    let shape = b"dddd/dd/dd dd:dd:dd";
    let ok = head.bytes().zip(shape).all(|(b, s)| match s {
        b'd' => b.is_ascii_digit(),
        other => b == *other,
    });
    if ok { head.to_owned() } else { String::new() }
}

/// `YYYY/MM/DD HH:MM:SS ***** LOG FILE OPENING *****` (or the marker alone): written by the
/// client itself when it starts, with no `[... Client ...]` header, so no chat line has it.
fn log_opening(line: &str) -> bool {
    const MARK: &str = "***** LOG FILE OPENING *****";
    let rest = if time_stamp(line).is_empty() {
        line
    } else {
        &line[19..]
    };
    rest.trim() == MARK
}

fn login_server(message: &str) -> Option<Event> {
    let target = message.strip_prefix("Async connecting to ")?;
    let (host, port) = target.rsplit_once(':')?;
    let valid_host = host.contains(".login.pathofexile")
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    (valid_host && !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()))
        .then_some(Event::CharacterSelect)
}

/// The text after the `[LEVEL Client pid] ` header; the whole line when there is none.
fn message(line: &str) -> &str {
    let Some(open) = line.find('[') else {
        return line;
    };
    // The header is `[INFO Client 123]`, `[DEBUG Client 123]`, ...: two or three words.
    let Some(close) = line[open..].find("] ").map(|i| open + i) else {
        return line;
    };
    let tag = &line[open + 1..close];
    if tag.contains(" Client ") || tag.ends_with(" Client") {
        &line[close + 2..]
    } else {
        line
    }
}

/// `<name> has been slain.`
fn slain(text: &str) -> Option<Event> {
    let character = text.strip_suffix(" has been slain.")?;
    let valid = !character.is_empty()
        && character
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-');
    valid.then(|| Event::Death {
        character: character.to_owned(),
    })
}

/// `<name> has joined the area.` / `<name> has left the area.`
fn other_player(text: &str) -> Option<Event> {
    let name = text
        .strip_suffix(" has joined the area.")
        .or_else(|| text.strip_suffix(" has left the area."))?;
    let valid = !name.is_empty()
        && name.chars().count() <= 40
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-');
    valid.then(|| Event::OtherPlayer {
        tag: crate::identity::player_tag(name),
    })
}

fn level_up(text: &str) -> Option<Event> {
    let (head, level) = text.rsplit_once(" is now level ")?;
    let level: u32 = level.trim().parse().ok()?;
    let (character, class) = head.strip_suffix(')')?.split_once(" (")?;
    let valid_name = !character.is_empty()
        && character
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-');
    // Classes and ascendancies: "Monk", "Blood Mage", "Acolyte of Chayula",
    // "Master-at-Arms". Words of letters (hyphens inside a word) joined by single spaces.
    let valid_class = class.split(' ').all(|word| {
        !word.is_empty()
            && !word.starts_with('-')
            && !word.ends_with('-')
            && word.chars().all(|c| c.is_alphabetic() || c == '-')
    });
    if !valid_name || !valid_class || !(1..=100).contains(&level) {
        return None;
    }
    Some(Event::LevelUp {
        character: character.to_owned(),
        class: class.to_owned(),
        level,
    })
}

fn entered(text: &str) -> Option<Event> {
    let area = text.strip_prefix("You have entered ")?.strip_suffix('.')?;
    area_event(area)
}

fn scene(message: &str) -> Option<Event> {
    let area = message
        .strip_prefix("[SCENE] Set Source [")?
        .strip_suffix(']')?;
    area_event(area)
}

fn area_event(area: &str) -> Option<Event> {
    let area = area.trim();
    // The game logs placeholders while loading.
    if area.is_empty() || area.starts_with('(') {
        return None;
    }
    Some(Event::ZoneEntered {
        area: area.to_owned(),
    })
}

fn generating(message: &str) -> Option<Event> {
    let rest = message.strip_prefix("Generating level ")?;
    let (level, rest) = rest.split_once(" area \"")?;
    let (area_id, rest) = rest.split_once('"')?;
    if !rest.starts_with(" with seed ") || area_id.is_empty() {
        return None;
    }
    Some(Event::AreaGenerated {
        area_level: level.parse().ok()?,
        area_id: area_id.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "2026/11/29 18:23:45 123456789 cff94598 [INFO Client 4242]";

    #[test]
    fn deaths_are_system_lines_only() {
        assert_eq!(
            parse_line(&format!("{H} : Test_Char has been slain.\r\n")),
            Some(Event::Death {
                character: "Test_Char".into()
            })
        );
        // Chat cannot fake it: a sender prefix, a channel, odd characters, other wording.
        for line in [
            "$Seller: Test_Char has been slain.",
            "#Global: : Test_Char has been slain.",
            ": Test Char has been slain.",
            ": Test_Char has been slain",
            ": has been slain.",
        ] {
            assert_eq!(parse_line(&format!("{H} {line}")), None, "{line}");
        }
    }

    #[test]
    fn other_players_are_a_tag_never_a_name() {
        let tag = crate::identity::player_tag("Party_Pal");
        assert_eq!(
            parse_line(&format!("{H} : Party_Pal has joined the area.\r\n")),
            Some(Event::OtherPlayer { tag })
        );
        assert_eq!(
            parse_line(&format!("{H} : Party_Pal has left the area.")),
            Some(Event::OtherPlayer { tag })
        );
        let debug = format!(
            "{:?}",
            parse_line(&format!("{H} : Party_Pal has joined the area."))
        );
        assert!(!debug.contains("Party_Pal"), "{debug}");
        for line in [
            "#Global: Party_Pal has joined the area.",
            "Someone: Party_Pal has joined the area.",
            ": Two Words has joined the area.",
            ": Party_Pal has joined the area",
        ] {
            assert_eq!(parse_line(&format!("{H} {line}")), None, "{line}");
        }
    }

    #[test]
    fn level_up() {
        assert_eq!(
            parse_line(&format!("{H} : Test_Char (Monk) is now level 12\r\n")),
            Some(Event::LevelUp {
                character: "Test_Char".into(),
                class: "Monk".into(),
                level: 12
            })
        );
    }

    #[test]
    fn ascendancy_with_spaces() {
        for class in [
            "Acolyte of Chayula",
            "Blood Mage",
            "Smith of Kitava",
            "Gemling Legionnaire",
            "Master at Arms",
            "Master-at-Arms",
        ] {
            assert_eq!(
                parse_line(&format!("{H} : Test_Char ({class}) is now level 40")),
                Some(Event::LevelUp {
                    character: "Test_Char".into(),
                    class: class.into(),
                    level: 40
                }),
                "{class}"
            );
        }
        for class in [
            " Blood Mage",
            "Blood Mage ",
            "Blood  Mage",
            "",
            "Mage2",
            "-Mage",
            "Mage-",
        ] {
            assert_eq!(
                parse_line(&format!("{H} : Test_Char ({class}) is now level 40")),
                None,
                "{class:?}"
            );
        }
    }

    #[test]
    fn zone_lines() {
        let zone = |a: &str| Some(Event::ZoneEntered { area: a.into() });
        assert_eq!(
            parse_line(&format!("{H} : You have entered Clearfell.")),
            zone("Clearfell")
        );
        assert_eq!(
            parse_line(&format!("{H} [SCENE] Set Source [The Grelwood]")),
            zone("The Grelwood")
        );
        assert_eq!(
            parse_line(&format!("{H} [SCENE] Set Source [(null)]")),
            None
        );
        assert_eq!(
            parse_line(
                "2026/11/29 18:23:44 123456700 1186a0e0 [DEBUG Client 4242] Generating level 15 area \"G1_4\" with seed 2785071526"
            ),
            Some(Event::AreaGenerated {
                area_level: 15,
                area_id: "G1_4".into()
            })
        );
    }

    #[test]
    fn login_server_connection_is_a_character_select() {
        assert_eq!(
            parse_line(&format!(
                "{H} Async connecting to sao.login.pathofexile2.com:21271"
            )),
            Some(Event::CharacterSelect)
        );
        for line in [
            // The instance server and the lines around the login one are not it.
            format!("{H} Connecting to instance server at 192.0.2.1:21360 "),
            format!("{H} Connected to sao.login.pathofexile2.com in 47ms."),
            format!("{H} Async connecting to example.com:21271"),
            format!("{H} Async connecting to sao.login.pathofexile2.com:"),
            format!("{H} Async connecting to sao.login.pathofexile2.com:12ab"),
            // Chat and whispers cannot fake it.
            format!("{H} #Global: Async connecting to sao.login.pathofexile2.com:21271"),
            format!("{H} Someone: Async connecting to sao.login.pathofexile2.com:21271"),
        ] {
            assert_eq!(parse_line(&line), None, "{line}");
        }
    }

    #[test]
    fn client_start_marker() {
        for line in [
            "2026/12/11 19:00:00 ***** LOG FILE OPENING *****\r\n",
            "***** LOG FILE OPENING *****",
        ] {
            assert_eq!(parse_line(line), Some(Event::ClientOpened), "{line}");
        }
        for line in [
            format!("{H} #Global: ***** LOG FILE OPENING *****"),
            format!("{H} : ***** LOG FILE OPENING *****"),
            format!("{H} ***** LOG FILE OPENING *****"),
            "2026/12/11 19:00:00 ***** LOG FILE OPENING ***** extra".into(),
        ] {
            assert_eq!(parse_line(&line), None, "{line}");
        }
    }

    #[test]
    fn chat_cannot_fake_events() {
        for line in [
            format!("{H} #Global: Fake (Monk) is now level 99"),
            format!("{H} @From Someone: You have entered Clearfell."),
            format!("{H} Someone: Fake (Monk) is now level 99"),
            format!("{H} : Two Words (Monk) is now level 5"),
            format!("{H} : Name (Monk) is now level 0"),
            format!("{H} : Name (Monk) is now level 101"),
            format!("{H} : Name (Monk) is now level x"),
            format!("{H} : You have entered Clearfell"),
            format!("{H} Generating level 15 area \"G1_4\""),
            String::new(),
            "garbage".into(),
        ] {
            assert_eq!(parse_line(&line), None, "{line}");
        }
    }

    #[test]
    fn lines_without_header() {
        assert!(matches!(
            parse_line(": Name (Ranger) is now level 3"),
            Some(Event::LevelUp { level: 3, .. })
        ));
    }

    #[test]
    fn passive_lines() {
        let at = "2026/11/29 18:23:45";
        assert_eq!(
            parse_line(&format!(
                "{H} Successfully allocated passive skill id: ranged31, name: Careful Aim\r\n"
            )),
            Some(Event::PassiveAllocated {
                id: "ranged31".into(),
                name: "Careful Aim".into(),
                at: at.into()
            })
        );
        assert_eq!(
            parse_line(&format!(
                "{H} Successfully unallocated passive skill id: slow_mitigation4_, name: Movement Speed "
            )),
            Some(Event::PassiveUnallocated {
                id: "slow_mitigation4_".into(),
                name: "Movement Speed".into(),
                at: at.into()
            })
        );
        assert_eq!(
            parse_line("[INFO Client 1] Successfully allocated passive skill id: a1, name: X"),
            Some(Event::PassiveAllocated {
                id: "a1".into(),
                name: "X".into(),
                at: String::new()
            })
        );
    }

    #[test]
    fn passive_lines_cannot_be_faked_in_chat_or_malformed() {
        for tail in [
            "#Someone: Successfully allocated passive skill id: ranged31, name: Careful Aim",
            "$Someone: Successfully allocated passive skill id: ranged31, name: Careful Aim",
            "@From Someone: Successfully allocated passive skill id: ranged31, name: Careful Aim",
            ": Successfully allocated passive skill id: ranged31, name: Careful Aim",
            "Successfully allocated passive skill id: , name: Careful Aim",
            "Successfully allocated passive skill id: bad id, name: Careful Aim",
            "Successfully allocated passive skill id: ranged31, name: ",
            "Successfully allocated passive skill id: ranged31",
            "Successfully reset passive skill id: ranged31, name: Careful Aim",
        ] {
            assert_eq!(parse_line(&format!("{H} {tail}")), None, "{tail}");
        }
    }

    #[test]
    fn npc_lines_only_from_names_a_player_cannot_have() {
        assert_eq!(
            parse_line(&format!(
                "{H} The Bloated Miller: More meat for the grinder!\r\n"
            )),
            Some(Event::NpcLine {
                speaker: "The Bloated Miller".into(),
                text: "More meat for the grinder!".into()
            })
        );
        assert_eq!(
            parse_line(&format!("{H} Draven, the Eternal Praetor: Kneel.")),
            Some(Event::NpcLine {
                speaker: "Draven, the Eternal Praetor".into(),
                text: "Kneel.".into()
            })
        );
        // Local chat (a player's one-word name), channels, whispers, and lines that are
        // not dialogue: never an NPC line.
        for line in [
            "Party_Pal: The Bloated Miller: hi",
            "Renly: Welcome.",
            "#Global Chatter: hi",
            "#Party_Pal: hi",
            "@From Party_Pal: hi",
            "%Party_Pal: hi",
            "&Party_Pal: hi",
            "$Party_Pal: wtb",
            "<GUILD> Party_Pal: hi",
            "the bloated miller: lower case",
            "The Bloated Miller:",
            "Connecting to instance server at 127.0.0.1:6112",
        ] {
            assert!(
                !matches!(
                    parse_line(&format!("{H} {line}")),
                    Some(Event::NpcLine { .. })
                ),
                "{line}"
            );
        }
        // The passive line has its own event, not an NPC line.
        assert!(matches!(
            parse_line(&format!(
                "{H} Successfully allocated passive skill id: a1, name: Thing"
            )),
            Some(Event::PassiveAllocated { .. })
        ));
    }

    #[test]
    fn other_system_lines_are_passed_on_and_chat_never_is() {
        assert_eq!(
            parse_line(&format!("{H} : You have received a Flask.")),
            Some(Event::SystemLine {
                text: "You have received a Flask.".into()
            })
        );
        // The known ones keep their own events.
        assert!(matches!(
            parse_line(&format!("{H} : You have entered Clearfell.")),
            Some(Event::ZoneEntered { .. })
        ));
        for line in [
            "#Global: : You have received a Flask.",
            "Someone: You have received x",
        ] {
            assert!(
                !matches!(
                    parse_line(&format!("{H} {line}")),
                    Some(Event::SystemLine { .. })
                ),
                "{line}"
            );
        }
        assert_eq!(parse_line(&format!("{H} : ")), None);
    }
}
