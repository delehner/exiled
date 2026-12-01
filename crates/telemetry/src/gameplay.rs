//! Turns what the game log shows into gameplay events (change `usage-telemetry`).
//!
//! The shell hands over each report of the log watcher as an [`Observed`] snapshot; the
//! tracker compares it with the last one and returns the events that follow: a level-up,
//! a zone entered, the time spent in an act, the deaths and the passives of a session and
//! the session's length. Names and zone text are only read here, to be mapped to an enum
//! or a number or to look up the character's random id ([`Characters`]); no event holds
//! them. The first snapshot after the app starts is the baseline (the log may replay old
//! lines), so only changes after it become events.

use domain::telemetry::events::{CharacterClass, MAX_ACT, MAX_LEVEL, MAX_NODE, TelemetryEvent};

use crate::events::{Characters, new_uuid};

/// What the log reports now, borrowed from the watcher's snapshot.
#[derive(Debug, Clone, Copy, Default)]
pub struct Observed<'a> {
    pub character: Option<&'a str>,
    pub class: Option<&'a str>,
    pub level: Option<u32>,
    pub area: Option<&'a str>,
    pub area_level: Option<u32>,
    /// Counts logins and character-select screens (`Progress::switches`).
    pub switches: u32,
}

/// An event and the character it is about (the random id).
pub type Emitted = (String, TelemetryEvent);

#[derive(Debug, Default)]
struct Session {
    uuid: String,
    named: bool,
    started: u64,
    level: Option<u8>,
    area: Option<String>,
    act: Option<u8>,
    act_since: u64,
    deaths: u16,
}

#[derive(Debug, Default)]
pub struct GameplayTracker {
    switches: Option<u32>,
    session: Option<Session>,
}

/// Campaign act of a zone, by the name the log shows. Approximate and incomplete on
/// purpose: a zone not listed has no act (the event says so) instead of a wrong one.
fn act_of(area: &str) -> Option<u8> {
    const ACTS: [(u8, &[&str]); 4] = [
        (
            1,
            &[
                "clearfell encampment",
                "clearfell",
                "mud burrow",
                "the grelwood",
                "red vale",
                "grim tangle",
                "cemetery of the eternals",
                "mausoleum of the praetor",
                "tomb of the consort",
                "hunting grounds",
                "freythorn",
                "ogham farmlands",
                "ogham village",
                "manor ramparts",
                "ogham manor",
            ],
        ),
        (
            2,
            &[
                "vastiri outskirts",
                "traitor's passage",
                "the halani gates",
                "keth",
                "lost city",
                "buried shrines",
                "mastodon badlands",
                "bone pits",
                "valley of the titans",
                "titan grotto",
                "deshar",
                "path of mourning",
                "spires of deshar",
                "mawdun quarry",
                "mawdun mine",
                "the dreadnought",
            ],
        ),
        (
            3,
            &[
                "sandswept marsh",
                "ziggurat encampment",
                "jungle ruins",
                "venom crypts",
                "infested barrens",
                "azak bog",
                "chimeral wetlands",
                "jiquani's machinarium",
                "jiquani's sanctum",
                "matlan waterways",
                "drowned city",
                "molten vault",
                "apex of filth",
                "temple of chaos",
                "utzaal",
                "aggorat",
            ],
        ),
        (
            4,
            &[
                "kingsmarch",
                "isle of kin",
                "volcanic warrens",
                "shrike island",
                "arastas",
                "ngakanu",
                "heart of the tribe",
                "abandoned prison",
                "excavation",
                "eye of hinekora",
                "halls of the dead",
            ],
        ),
    ];
    let name = area.trim().to_lowercase();
    ACTS.iter()
        .find(|(_, zones)| zones.contains(&name.as_str()))
        .map(|(act, _)| *act)
}

fn small(n: Option<u32>, max: u8) -> Option<u8> {
    n.and_then(|v| u8::try_from(v).ok())
        .filter(|v| (1..=max).contains(v))
}

impl GameplayTracker {
    /// Forgets the session without reporting it (telemetry turned off).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn close(&mut self, now: u64, out: &mut Vec<Emitted>) {
        let Some(s) = self.session.take() else {
            return;
        };
        let secs = |from: u64| u32::try_from(now.saturating_sub(from)).unwrap_or(u32::MAX);
        if let Some(act) = s.act.filter(|_| now > s.act_since) {
            out.push((
                s.uuid.clone(),
                TelemetryEvent::ActTime {
                    act,
                    secs: secs(s.act_since),
                },
            ));
        }
        if s.deaths > 0 {
            out.push((s.uuid.clone(), TelemetryEvent::Deaths { count: s.deaths }));
        }
        if now > s.started {
            out.push((
                s.uuid,
                TelemetryEvent::SessionEnded {
                    secs: secs(s.started),
                },
            ));
        }
    }

    /// The log's state changed. `now` is unix seconds.
    pub fn observe(
        &mut self,
        now: u64,
        obs: &Observed<'_>,
        characters: &mut Characters,
    ) -> Vec<Emitted> {
        let mut out = Vec::new();
        let first = self.switches.is_none();
        if self.switches.is_some_and(|s| s != obs.switches) {
            // A login or the character select screen: whoever played is done.
            self.close(now, &mut out);
        }
        self.switches = Some(obs.switches);

        // Who is playing: the named character's stored id, else this login's anonymous
        // one (the log names the character only with a level-up line).
        let named = obs.character.and_then(|n| characters.uuid_for(n).ok());
        if let (Some(s), Some(id)) = (&mut self.session, &named)
            && s.uuid != *id
        {
            if s.named {
                self.close(now, &mut out);
            } else {
                s.uuid.clone_from(id);
                s.named = true;
            }
        }
        if self.session.is_none() {
            let (uuid, is_named) = match named {
                Some(id) => (id, true),
                None => match new_uuid() {
                    Ok(id) => (id, false),
                    Err(_) => return out,
                },
            };
            self.session = Some(Session {
                uuid,
                named: is_named,
                started: now,
                act_since: now,
                ..Session::default()
            });
        }
        let Some(s) = self.session.as_mut() else {
            return out;
        };

        let level = small(obs.level, MAX_LEVEL);
        if let (Some(new), true) = (level, !first)
            && s.level.is_none_or(|old| new > old)
        {
            out.push((
                s.uuid.clone(),
                TelemetryEvent::LevelUp {
                    level: new,
                    class: obs
                        .class
                        .map_or(CharacterClass::Other, CharacterClass::from_log),
                },
            ));
        }
        s.level = level.or(s.level);

        if let Some(area) = obs.area
            && s.area.as_deref() != Some(area)
        {
            let act = act_of(area);
            if !first {
                if let (Some(new), Some(old)) = (act, s.act)
                    && new != old
                    && now > s.act_since
                {
                    out.push((
                        s.uuid.clone(),
                        TelemetryEvent::ActTime {
                            act: old,
                            secs: u32::try_from(now - s.act_since).unwrap_or(u32::MAX),
                        },
                    ));
                }
                out.push((
                    s.uuid.clone(),
                    TelemetryEvent::ZoneEntered {
                        area_level: small(obs.area_level, MAX_LEVEL),
                        act: act.filter(|a| (1..=MAX_ACT).contains(a)),
                    },
                ));
            }
            // A zone with no act (hideout, a map) leaves the act's clock running.
            if act.is_some() && act != s.act {
                s.act = act;
                s.act_since = now;
            }
            s.area = Some(area.to_owned());
        }
        out
    }

    /// The game log reported a death of the playing character (the parser does not yet;
    /// the count goes out with the session).
    pub fn record_death(&mut self) {
        if let Some(s) = &mut self.session {
            s.deaths = s.deaths.saturating_add(1);
        }
    }

    /// A passive node was allocated: its id, nothing else.
    pub fn passive_allocated(&self, node: u32) -> Option<Emitted> {
        let s = self.session.as_ref()?;
        (1..=MAX_NODE)
            .contains(&node)
            .then(|| (s.uuid.clone(), TelemetryEvent::PassiveAllocated { node }))
    }

    /// The app is closing: reports the session.
    pub fn finish(&mut self, now: u64) -> Vec<Emitted> {
        let mut out = Vec::new();
        self.close(now, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::telemetry::events::valid_uuid;

    fn obs<'a>(
        name: Option<&'a str>,
        level: Option<u32>,
        area: Option<&'a str>,
        switches: u32,
    ) -> Observed<'a> {
        Observed {
            character: name,
            class: name.map(|_| "Witch Hunter"),
            level,
            area,
            area_level: Some(12),
            switches,
        }
    }

    fn types(out: &[Emitted]) -> Vec<TelemetryEvent> {
        out.iter().map(|(_, e)| *e).collect()
    }

    #[test]
    fn baseline_then_level_up_and_zones() {
        let mut t = GameplayTracker::default();
        let mut c = Characters::default();
        // First snapshot: baseline, nothing is reported.
        assert!(
            t.observe(
                100,
                &obs(Some("Test_Char"), Some(5), Some("Clearfell"), 1),
                &mut c
            )
            .is_empty()
        );
        let out = t.observe(
            110,
            &obs(Some("Test_Char"), Some(6), Some("Clearfell"), 1),
            &mut c,
        );
        assert_eq!(
            types(&out),
            [TelemetryEvent::LevelUp {
                level: 6,
                class: CharacterClass::WitchHunter
            }]
        );
        assert!(valid_uuid(&out[0].0));
        assert_eq!(out[0].0, c.uuid_for("Test_Char").unwrap());
        // Same level again: nothing. A lower one (a different reading): nothing.
        assert!(
            t.observe(
                111,
                &obs(Some("Test_Char"), Some(6), Some("Clearfell"), 1),
                &mut c
            )
            .is_empty()
        );
        let out = t.observe(
            160,
            &obs(Some("Test_Char"), Some(6), Some("Mud Burrow"), 1),
            &mut c,
        );
        assert_eq!(
            types(&out),
            [TelemetryEvent::ZoneEntered {
                area_level: Some(12),
                act: Some(1)
            }]
        );
    }

    #[test]
    fn time_per_act_when_the_act_changes_and_a_hideout_does_not_count_as_one() {
        let mut t = GameplayTracker::default();
        let mut c = Characters::default();
        t.observe(0, &obs(Some("A"), Some(30), Some("Clearfell"), 1), &mut c);
        let out = t.observe(100, &obs(Some("A"), Some(30), Some("Hideout"), 1), &mut c);
        assert_eq!(
            types(&out),
            [TelemetryEvent::ZoneEntered {
                area_level: Some(12),
                act: None
            }]
        );
        let out = t.observe(
            400,
            &obs(Some("A"), Some(30), Some("Vastiri Outskirts"), 1),
            &mut c,
        );
        assert_eq!(
            types(&out),
            [
                TelemetryEvent::ActTime { act: 1, secs: 400 },
                TelemetryEvent::ZoneEntered {
                    area_level: Some(12),
                    act: Some(2)
                }
            ]
        );
    }

    #[test]
    fn a_session_ends_at_a_new_login_with_deaths_and_length() {
        let mut t = GameplayTracker::default();
        let mut c = Characters::default();
        t.observe(0, &obs(Some("A"), Some(10), Some("Clearfell"), 1), &mut c);
        t.record_death();
        t.record_death();
        let out = t.observe(600, &obs(None, None, None, 2), &mut c);
        assert_eq!(
            types(&out),
            [
                TelemetryEvent::ActTime { act: 1, secs: 600 },
                TelemetryEvent::Deaths { count: 2 },
                TelemetryEvent::SessionEnded { secs: 600 }
            ]
        );
        let id = c.uuid_for("A").unwrap();
        assert!(out.iter().all(|(who, _)| *who == id));
    }

    #[test]
    fn before_the_log_names_the_character_events_use_an_anonymous_id_then_the_stored_one() {
        let mut t = GameplayTracker::default();
        let mut c = Characters::default();
        t.observe(0, &obs(None, None, Some("Clearfell"), 1), &mut c);
        let out = t.observe(30, &obs(None, None, Some("Mud Burrow"), 1), &mut c);
        let anonymous = out[0].0.clone();
        assert!(valid_uuid(&anonymous));
        assert!(c.is_empty(), "no name, nothing stored");
        let out = t.observe(40, &obs(Some("A"), Some(3), Some("Mud Burrow"), 1), &mut c);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, c.uuid_for("A").unwrap());
        assert_ne!(out[0].0, anonymous);
    }

    #[test]
    fn nothing_that_comes_out_holds_a_name_or_zone_text() {
        let mut t = GameplayTracker::default();
        let mut c = Characters::default();
        t.observe(
            0,
            &obs(Some("Secret_Name"), Some(1), Some("Secret Zone"), 1),
            &mut c,
        );
        let mut all = t.observe(
            50,
            &obs(Some("Secret_Name"), Some(2), Some("Another Secret"), 1),
            &mut c,
        );
        all.extend(t.finish(900));
        let json = serde_json::to_string(&all.iter().map(|(who, e)| (who, e)).collect::<Vec<_>>())
            .unwrap();
        for leaked in ["Secret", "secret", "Witch Hunter"] {
            assert!(!json.contains(leaked), "{json}");
        }
        assert!(t.passive_allocated(0).is_none());
    }

    #[test]
    fn finish_reports_the_session_once() {
        let mut t = GameplayTracker::default();
        let mut c = Characters::default();
        t.observe(0, &obs(Some("A"), Some(10), None, 1), &mut c);
        assert_eq!(
            types(&t.finish(120)),
            [TelemetryEvent::SessionEnded { secs: 120 }]
        );
        assert!(t.finish(130).is_empty());
    }
}
