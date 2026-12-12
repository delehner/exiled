//! Every league folder of `data/` loads, holds together and maps real item texts; plus
//! timings on the real pool.
//!
//! Only `data/synthetic/` is committed. The real league (`data/conquerors-of-wraeclast/`, from
//! `cargo xtask crafting-data --id conquerors-of-wraeclast`) is game-derived and never in git: the
//! tests that need it say so and pass without it; with it, every folder is checked.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crafting::data::{ModKind, RarityLimits};
use crafting::{
    Affix, Engine, Item, League, OptimizeRequest, Requirement, SimOptions, Strategy, Target,
};

const REAL: &str = "conquerors-of-wraeclast";

fn data_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn leagues() -> Vec<(PathBuf, League)> {
    let folders = League::folders(&data_root()).expect("data/ is readable");
    assert!(!folders.is_empty(), "no league folder under data/");
    folders
        .into_iter()
        .map(|f| {
            let league = League::load(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            (f, league)
        })
        .collect()
}

fn load(id: &str) -> (League, Engine) {
    let league = League::load(&data_root().join(id)).unwrap_or_else(|e| panic!("{id}: {e}"));
    let engine = Engine::new(league.dataset.clone()).expect("valid dataset");
    (league, engine)
}

/// The real league, when generated locally.
fn real() -> Option<(League, Engine)> {
    if data_root().join(REAL).join("mods.json").is_file() {
        Some(load(REAL))
    } else {
        eprintln!(
            "skipped: no data/{REAL}/ (generate it with `cargo xtask crafting-data --id {REAL}`)"
        );
        None
    }
}

/// Rules flow into the engine's dataset: limits, per-class caps, mod kinds.
fn assert_rules_reach_the_engine(name: &str, league: &League) {
    let data = &league.dataset;
    assert_eq!(data.limits, league.rules.limits, "{name}: limits");
    for class in &data.classes {
        assert_eq!(
            class.rarities,
            league.rules.class_limits.get(&class.id).copied(),
            "{name}: caps of {}",
            class.id
        );
    }
}

#[test]
fn every_league_folder_holds_together() {
    for (folder, league) in leagues() {
        let name = folder.display().to_string();
        let data = &league.dataset;
        let engine =
            Engine::new(data.clone()).unwrap_or_else(|e| panic!("{name}: engine refuses it: {e}"));
        assert!(!league.manifest.attribution.is_empty());
        assert!(league.manifest.sources.iter().all(|s| !s.pin.is_empty()));

        // Every class has bases; the built-in strategies' methods exist.
        for class in &data.classes {
            assert!(
                data.bases.iter().any(|b| b.class == class.id),
                "{name}: class {} has no base",
                class.id
            );
        }
        for id in ["transmute", "augment", "regal", "exalt", "alchemy", "chaos"] {
            assert!(data.methods.iter().any(|m| m.id == id), "{name}: no `{id}`");
        }

        // pools.json: known mods, right affix, rolling on some base of the class.
        let by_id: HashMap<&str, &crafting::data::ModDef> =
            data.mods.iter().map(|m| (m.id.as_str(), m)).collect();
        for (class, affixes) in &league.pools {
            let bases: Vec<&crafting::data::Base> =
                data.bases.iter().filter(|b| &b.class == class).collect();
            assert!(
                !bases.is_empty(),
                "{name}: pools.json class {class} has no base"
            );
            for (affix, types) in affixes {
                for (ty, ids) in types {
                    let mut last_level = 0;
                    for id in ids {
                        let m = by_id
                            .get(id.as_str())
                            .unwrap_or_else(|| panic!("{name}: pools.json: unknown mod {id}"));
                        assert_eq!(m.affix, *affix, "{name}: {id} affix");
                        assert_eq!(&league.mod_types[id], ty, "{name}: {id} type");
                        assert!(m.level >= last_level, "{name}: {class}/{ty} not by level");
                        last_level = m.level;
                        let rolls = bases.iter().any(|b| {
                            m.weights
                                .iter()
                                .find(|w| w.tag == "default" || b.tags.contains(&w.tag))
                                .is_some_and(|w| w.weight > 0)
                        });
                        assert!(rolls, "{name}: {id} can't roll on any {class}");
                    }
                }
            }
        }

        // Source tiers: within a mod type and affix, higher level never means a worse tier.
        // Only mods that roll: an essence's guaranteed mod (no weight) shares the type of
        // the rolled ones without being one of their tiers.
        let mut by_type: HashMap<(&str, Affix, ModKind), Vec<&crafting::data::ModDef>> =
            HashMap::new();
        for m in data
            .mods
            .iter()
            .filter(|m| m.weights.iter().any(|w| w.weight > 0))
        {
            by_type
                .entry((league.mod_types[&m.id].as_str(), m.affix, m.kind))
                .or_default()
                .push(m);
        }
        for ((ty, _, _), mods) in by_type {
            for a in &mods {
                for b in &mods {
                    if a.level > b.level {
                        assert!(a.tier < b.tier, "{name}: {ty}: {} vs {}", a.id, b.id);
                    }
                }
            }
        }

        // Rules: every per-class cap names a class; every essence mod exists (engine checks).
        for class in league.rules.class_limits.keys() {
            assert!(data.classes.iter().any(|c| &c.id == class));
        }
        assert_rules_reach_the_engine(&name, &league);

        // A step on every class's first base works.
        let seen: BTreeSet<&str> = data.bases.iter().map(|b| b.class.as_str()).collect();
        for class in seen {
            let base = data.bases.iter().find(|b| b.class == class).unwrap();
            let item = Item::normal(&base.id, 82);
            engine
                .step(&item, "transmute", None)
                .unwrap_or_else(|e| panic!("{name}: transmute on {}: {e}", base.name));
        }
    }
}

fn parse_fixture(name: &str) -> item_parser::Item {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../item_parser/tests/fixtures")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap();
    item_parser::parse(&text).unwrap()
}

const JEWEL_CAPS: RarityLimits = RarityLimits {
    normal: crafting::data::AffixLimit {
        prefixes: 0,
        suffixes: 0,
    },
    magic: crafting::data::AffixLimit {
        prefixes: 1,
        suffixes: 1,
    },
    rare: crafting::data::AffixLimit {
        prefixes: 2,
        suffixes: 2,
    },
};

#[test]
fn synthetic_league_is_committed_and_fills_the_engine_rules() {
    let (league, e) = load("synthetic");
    assert!(league.manifest.attribution.contains("SYNTHETIC"));
    let data = e.data();
    assert_eq!(data.limits.crafted, Some(1));
    assert_eq!(data.limits.desecrated, Some(1));
    let jewel = data.classes.iter().find(|c| c.id == "Jewel").unwrap();
    assert_eq!(jewel.rarities, Some(JEWEL_CAPS));
    let desecrated = data
        .mods
        .iter()
        .find(|m| m.kind == ModKind::Desecrated)
        .expect("a desecrated mod");
    assert!(desecrated.tags.iter().any(|t| t == "ulaman"));
    assert!(data.mods.iter().any(|m| m.kind == ModKind::Regular));
}

#[test]
fn real_league_fills_limits_caps_and_mod_kinds() {
    let Some((league, e)) = real() else { return };
    let data = e.data();
    assert_eq!(data.limits.crafted, Some(1), "one crafted mod (0.5.0)");
    assert_eq!(
        data.limits.desecrated,
        Some(1),
        "one desecrated mod (0.5.0)"
    );
    let jewel = data
        .classes
        .iter()
        .find(|c| c.id == "Jewel")
        .expect("Jewel class");
    assert_eq!(jewel.rarities, Some(JEWEL_CAPS), "basic jewels: 2+2");
    let desecrated: Vec<_> = data
        .mods
        .iter()
        .filter(|m| m.kind == ModKind::Desecrated)
        .collect();
    assert!(desecrated.len() > 200, "{} desecrated", desecrated.len());
    for god in ["ulaman", "amanamu", "kurgal"] {
        assert!(
            desecrated.iter().any(|m| m.tags.iter().any(|t| t == god)),
            "no desecrated mod tagged {god}"
        );
    }
    assert!(
        data.mods
            .iter()
            .filter(|m| m.kind == ModKind::Regular)
            .count()
            > 1_500
    );
    assert_rules_reach_the_engine(REAL, &league);
}

#[test]
fn item_texts_map_onto_the_synthetic_league() {
    let (_, e) = load("synthetic");
    let ring = e
        .from_parsed(&parse_fixture("rare_ring_simple.txt"))
        .unwrap();
    assert!(ring.unmatched.is_empty(), "{:?}", ring.unmatched);
    assert_eq!(ring.item.mods.len(), 4);
    assert!(ring.item.mods.iter().all(|m| !m.values.is_empty()));
    e.pool(&ring.item, 0).unwrap();
}

#[test]
fn real_item_texts_map_onto_the_data() {
    let Some((_, e)) = real() else { return };

    // Simple Ctrl+C, rare ring: four explicit lines, all regular mods.
    let ring = e
        .from_parsed(&parse_fixture("rare_ring_simple.txt"))
        .unwrap();
    assert!(ring.unmatched.is_empty(), "{:?}", ring.unmatched);
    assert_eq!(ring.item.mods.len(), 4);
    assert!(
        ring.item.mods.iter().all(|m| !m.values.is_empty()),
        "{:?}",
        ring.item.mods
    );
    assert_eq!(
        e.data()
            .bases
            .iter()
            .find(|b| b.id == ring.item.base)
            .unwrap()
            .name,
        "Sapphire Ring"
    );

    // Advanced text, magic two-hand mace: base found inside the magic name, tiers kept.
    let mace = e
        .from_parsed(&parse_fixture("magic_mace_advanced.txt"))
        .unwrap();
    assert!(mace.unmatched.is_empty(), "{:?}", mace.unmatched);
    assert_eq!(mace.item.mods.len(), 2);
    // Matched by affix name; a roll outside the data's ranges (older patch) keeps no values.
    assert!(
        mace.item
            .mods
            .iter()
            .any(|m| m.id.starts_with("LocalAddedLightningDamageTwoHand"))
    );

    // Advanced rare gloves with a desecrated and a fractured mod.
    let gloves = e
        .from_parsed(&parse_fixture("rare_gloves_fractured.txt"))
        .unwrap();
    assert_eq!(
        gloves.skipped.len(),
        1 + 2,
        "desecrated + 2 rune lines: {:?}",
        gloves.skipped
    );
    assert!(gloves.item.mods.iter().any(|m| m.fractured));

    // Whatever maps must be a valid engine item.
    for name in [
        "rare_ring_simple.txt",
        "magic_mace_advanced.txt",
        "rare_bow_advanced.txt",
        "magic_jewel_ruby.txt",
        "normal_helmet.txt",
        "rare_crossbow_fractured.txt",
    ] {
        let mapped = e.from_parsed(&parse_fixture(name)).unwrap();
        e.pool(&mapped.item, 0)
            .unwrap_or_else(|err| panic!("{name}: {err} ({mapped:?})"));
        eprintln!(
            "{name}: {} mods mapped, unmatched {:?}, skipped {}, ambiguous {}",
            mapped.item.mods.len(),
            mapped.unmatched,
            mapped.skipped.len(),
            mapped.ambiguous.len()
        );
    }
}

fn body_target(e: &Engine) -> (Item, Target) {
    let base = e
        .data()
        .bases
        .iter()
        .find(|b| b.class == "Body Armour" && b.tags.iter().any(|t| t == "str_armour"))
        .expect("a strength body armour");
    let item = Item::normal(&base.id, 82);
    let target = Target {
        base: base.id.clone(),
        requirements: vec![
            Requirement::group("IncreasedLife").max_tier(3),
            Requirement::group("FireResistance").max_tier(3),
        ],
    };
    (item, target)
}

fn prices() -> HashMap<String, f64> {
    [
        ("Orb of Transmutation", 0.1),
        ("Orb of Augmentation", 0.2),
        ("Regal Orb", 1.0),
        ("Exalted Orb", 1.0),
        ("Orb of Alchemy", 0.5),
        ("Chaos Orb", 2.0),
        ("Orb of Annulment", 3.0),
        ("Greater Exalted Orb", 5.0),
        ("Perfect Exalted Orb", 40.0),
        ("Greater Chaos Orb", 6.0),
        ("Perfect Chaos Orb", 30.0),
        ("Divine Orb", 100.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

#[test]
fn real_pool_evaluates_quickly() {
    let Some((_, e)) = real() else { return };
    let (item, target) = body_target(&e);
    let t = Instant::now();
    let ex = e
        .evaluate_exact(
            &item,
            &Strategy::transmute_regal_exalt(1, 3),
            &target,
            &prices(),
            Some(1.0),
        )
        .unwrap();
    let exact = t.elapsed();
    assert!(ex.p_hit > 0.0 && ex.p_hit < 1.0);
    let t = Instant::now();
    let step = e.step(&item, "alchemy", Some(&target)).unwrap();
    let alchemy = t.elapsed();
    assert!(!step.exact);
    eprintln!(
        "real pool ({} mods): lumped exact {exact:?} (p = {:.5}, {:?}), alchemy step {alchemy:?}",
        e.data().mods.len(),
        ex.p_hit,
        ex.model
    );
}

/// Release timings and lumped vs simulated on the real pool:
/// `cargo test -p crafting --release --test league_data -- --ignored --nocapture`.
#[test]
#[ignore]
fn real_pool_timings_and_validation() {
    let (league, e) = real().expect("needs the real league data");
    let (item, target) = body_target(&e);
    let t = Instant::now();
    let load = League::load(&data_root().join(REAL)).map(|_| ());
    let load_time = t.elapsed();
    load.unwrap();
    let t = Instant::now();
    let _ = Engine::new(league.dataset.clone()).unwrap();
    let engine_time = t.elapsed();

    let t = Instant::now();
    let step = e.step(&item, "alchemy", Some(&target)).unwrap();
    let alchemy = t.elapsed();
    assert!(!step.exact);
    assert!(alchemy.as_secs_f64() < 1.0, "alchemy step {alchemy:?}");

    for s in [
        Strategy::transmute_regal_exalt(1, 3),
        Strategy::chaos_spam(20),
    ] {
        let t = Instant::now();
        let ev = e
            .evaluate(
                &item,
                &s,
                &target,
                &prices(),
                Some(1.0),
                &SimOptions {
                    runs: 300,
                    time_budget: None,
                    max_attempts: 1_000_000,
                    ..SimOptions::default()
                },
            )
            .unwrap();
        let total = t.elapsed();
        let ex = ev.exact.unwrap();
        let sim = &ev.simulated;
        let se = (ex.p_hit * (1.0 - ex.p_hit) / sim.attempts as f64).sqrt();
        eprintln!(
            "{}: lumped p = {:.5}, simulated p = {:.5} ({} attempts), expected cost {:.1} vs {:.1}, \
             p50 {:?} p90 {:?}, evaluate {total:?}",
            s.name,
            ex.p_hit,
            sim.p_hit,
            sim.attempts,
            ex.expected_cost.unwrap(),
            sim.mean_cost.unwrap(),
            sim.p50_cost,
            sim.p90_cost
        );
        assert!((sim.p_hit - ex.p_hit).abs() <= 4.0 * se + 0.05 * ex.p_hit);
    }
    // The optimizer: every plan of the library, simulated, then the MDP policy.
    let mut req = OptimizeRequest::new(target.clone(), 82, 1.0);
    req.top = 100;
    req.time_budget = Some(Duration::from_secs(120));
    req.policy = false;
    let t = Instant::now();
    let plans = e.optimize(&req, &prices()).unwrap();
    let optimize = t.elapsed();
    for r in plans.ranked.iter().take(5) {
        eprintln!(
            "  {}: expected {:?} (exact {}), p50 {:?}, p90 {:?}",
            r.id, r.expected_cost, r.exact, r.p50_cost, r.p90_cost
        );
    }
    for skipped in &plans.skipped {
        eprintln!("  skipped {}: {}", skipped.id, skipped.reason);
    }
    req.policy = true;
    let t = Instant::now();
    let with_policy = e.optimize(&req, &prices()).unwrap();
    let optimize_policy = t.elapsed();
    let policy = with_policy.policy.as_ref();
    eprintln!(
        "optimize: {} plans ranked, {} skipped, timed out {}, {optimize:?}; with MDP policy \
         {optimize_policy:?} (policy {:?} states {:?}, converged {:?})",
        plans.ranked.len(),
        plans.skipped.len(),
        plans.timed_out,
        policy.and_then(|p| p.expected_cost),
        policy.map(|p| p.states),
        policy.map(|p| p.converged),
    );
    assert!(!plans.ranked.is_empty(), "{:?}", plans.skipped);
    eprintln!(
        "load {load_time:?}, Engine::new {engine_time:?}, alchemy step {alchemy:?}, {} mods",
        e.data().mods.len()
    );
}

/// Other game data under `data/` (the build guide's passive tree manifest has no league) is
/// not taken for a league folder; a league folder whose manifest is broken still is, so it
/// fails loudly.
#[test]
fn folders_skip_non_league_data() {
    let root = std::env::temp_dir().join(format!("exiled-folders-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (dir, manifest) in [
        ("league", r#"{"schema_version":1,"league":"Synthetic"}"#),
        ("passive-tree", r#"{"schema":1,"file":"tree.json"}"#),
        ("broken", "{ not json"),
    ] {
        std::fs::create_dir_all(root.join(dir)).expect("temp dir");
        std::fs::write(root.join(dir).join("manifest.json"), manifest).expect("manifest");
    }
    std::fs::create_dir_all(root.join("empty")).expect("temp dir");
    let found: Vec<String> = League::folders(&root)
        .expect("readable")
        .iter()
        .filter_map(|p| p.file_name()?.to_str().map(str::to_string))
        .collect();
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(found, ["broken", "league"]);
}

/// What the shell's telemetry inference does with two price checks of the same item: map
/// both onto the league data and ask the engine which method explains the change (an
/// exalt adds one mod to a rare).
#[test]
fn two_checks_of_one_item_infer_the_method() {
    let (_, e) = load("synthetic");
    let text = |mods: &str| {
        format!(
            "Item Class: Rings\nRarity: Rare\nDoom Loop\nIron Ring\n--------\nItem Level: 75\n--------\n{mods}\n"
        )
    };
    let before = item_parser::parse(&text("+52 to maximum Life\n+12% to Fire Resistance")).unwrap();
    let after = item_parser::parse(&text(
        "+52 to maximum Life\n+12% to Fire Resistance\n+10% to Cold Resistance",
    ))
    .unwrap();
    let b = e.from_parsed(&before).unwrap();
    let a = e.from_parsed(&after).unwrap();
    assert!(b.unmatched.is_empty() && a.unmatched.is_empty());
    let found = e.infer(&b.item, &a.item).unwrap();
    let top = found.first().expect("a method explains one added mod");
    assert!(
        top.method.split('+').next().unwrap().ends_with("exalt"),
        "{found:?}"
    );
    let total: f64 = found.iter().map(|f| f.posterior).sum();
    assert!((total - 1.0).abs() < 1e-9);
}

/// The gloves of `rare_gloves_fractured.txt` (advanced text, a rune that adds a suffix and
/// lets Marksman mods roll): the hybrid "Stag's" is one mod. Without the rune effects the
/// Projectile mods are not in the base's pool; with them the base holds a fourth suffix and the
/// Marksman mods roll, and the one thing left is a tier the 0.5 data doesn't have.
#[test]
fn real_gloves_with_a_hybrid_and_runes_name_what_is_left() {
    let Some((league, _)) = real() else { return };
    let planner = crafting::EnginePlanner::from_league(&league).unwrap();
    let item = parse_fixture("rare_gloves_fractured.txt");
    let target = domain::CraftTarget::from_item(&item).unwrap();
    assert_eq!(target.stats.len(), 8);
    // Stag's: evasion and life, one modifier.
    assert_eq!(target.stats[0].hybrid, target.stats[1].hybrid);
    assert!(target.stats[0].hybrid.is_some());
    assert_ne!(target.stats[1].hybrid, target.stats[2].hybrid);
    // The runes: one more suffix, Marksman mods.
    assert_eq!(target.effects.len(), 2, "{:?}", target.effects);

    // Back-compat: the same target without the rune effects (an old saved target) is as before.
    let mut bare = target.clone();
    bare.effects.clear();
    let Err(domain::CraftError::Infeasible(issues)) = planner.map_target(&bare, 0) else {
        panic!("the Projectile rows can't roll on gloves without the rune");
    };
    let rows: Vec<usize> = issues.iter().flat_map(|i| i.drop().to_vec()).collect();
    assert_eq!(rows, [3, 4], "{issues:?}");
    assert!(issues.iter().all(
        |i| matches!(i, domain::CraftIssue::NotInPool { base, .. } if base == "Stalking Bracers")
    ));

    // With the runes: Projectile Damage rolls, a fourth suffix fits, and only the +2 skill
    // levels' tier 1 is not in this version of the data (its best is tier 2).
    let Err(domain::CraftError::Infeasible(issues)) = planner.map_target(&target, 0) else {
        panic!("tier 1 of +2 projectile skill levels is not in the 0.5 data");
    };
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(
        matches!(&issues[0], domain::CraftIssue::TierUnreachable { best: 2, drop, .. } if drop == &[4]),
        "{issues:?}"
    );

    // Loosened one tier, the whole target maps: the hybrid is one requirement, the rest are
    // the other six, desecrated and fractured kept.
    let mut loose = target.clone();
    loose.stats[4].max_tier = Some(2);
    let mapped = planner.map_target(&loose, 0).unwrap();
    assert_eq!(mapped.target.requirements.len(), 7, "{:?}", mapped.target);
    assert_eq!(
        mapped.target.requirements[0].group, "BaseLocalDefencesAndLife",
        "the hybrid is one mod of its own group"
    );
    assert_eq!(mapped.desecrated.len(), 1);
    assert_eq!(mapped.fractured.len(), 1);
}

/// Simple text (no headers, as a PoB item has): the same hybrid is found by its lines.
#[test]
fn real_gloves_in_simple_text_find_the_hybrid_by_its_lines() {
    let Some((league, _)) = real() else { return };
    let planner = crafting::EnginePlanner::from_league(&league).unwrap();
    let text = "Item Class: Gloves\nRarity: Rare\nBlood Talons\nStalking Bracers\n--------\nItem Level: 81\n--------\n41% increased Evasion Rating\n+47 to maximum Life\n+22 to Dexterity\n";
    let item = item_parser::parse(text).unwrap();
    let target = domain::CraftTarget::from_item(&item).unwrap();
    assert!(target.stats.iter().all(|s| s.hybrid.is_none()));
    let mapped = planner.map_target(&target, 0).unwrap();
    assert_eq!(mapped.target.requirements.len(), 2, "{:?}", mapped.target);
    assert_eq!(
        mapped.target.requirements[0].group,
        "BaseLocalDefencesAndLife"
    );
}

/// Flask mods carry `default` in the game files meaning "any flask": no other base may roll
/// one (the generator reads that entry as the `flask` tag).
#[test]
fn real_flask_mods_roll_only_on_flasks_and_charms() {
    let Some((_, engine)) = real() else { return };
    let data = engine.data();
    let flask_classes = ["LifeFlask", "ManaFlask", "UtilityFlask"];
    let mut flask_mods = 0;
    for m in data.mods.iter().filter(|m| m.id.starts_with("Flask")) {
        flask_mods += 1;
        for b in data
            .bases
            .iter()
            .filter(|b| !flask_classes.contains(&b.class.as_str()))
        {
            let tags = engine.base_tags(&b.id).unwrap();
            let weight = m
                .weights
                .iter()
                .find(|w| w.tag == "default" || tags.contains(&w.tag))
                .map_or(0, |w| w.weight);
            assert_eq!(weight, 0, "{} rolls on {} ({})", m.id, b.name, b.class);
        }
    }
    assert!(flask_mods > 0, "no flask mods in the data");
}

/// `area` (waystone) and `tablet` mods carry `default` meaning "any waystone" / "any tablet":
/// they roll only on their own class, whose caps are the hand-written ones.
fn assert_only_on_class(class: &str, is_tag: impl Fn(&str) -> bool, rare: (u32, u32)) {
    let Some((_, engine)) = real() else { return };
    let data = engine.data();
    let mut mods = 0;
    for m in data
        .mods
        .iter()
        .filter(|m| m.weights.iter().any(|w| w.weight > 0 && is_tag(&w.tag)))
    {
        mods += 1;
        for b in data.bases.iter().filter(|b| b.class != class) {
            let tags = engine.base_tags(&b.id).unwrap();
            let weight = m
                .weights
                .iter()
                .find(|w| w.tag == "default" || tags.contains(&w.tag))
                .map_or(0, |w| w.weight);
            assert_eq!(weight, 0, "{} rolls on {} ({})", m.id, b.name, b.class);
        }
    }
    assert!(mods > 0, "no {class} mods in the data");
    let bases: Vec<_> = data.bases.iter().filter(|b| b.class == class).collect();
    assert!(!bases.is_empty(), "no {class} bases");
    let caps = engine.caps(&bases[0].id).unwrap();
    assert_eq!((caps.rare.prefixes, caps.rare.suffixes), rare, "{class}");
    assert_eq!(
        (caps.magic.prefixes, caps.magic.suffixes),
        (1, 1),
        "{class}"
    );
    // Every base rolls something.
    for b in &bases {
        let tags = engine.base_tags(&b.id).unwrap();
        assert!(
            data.mods.iter().any(|m| m
                .weights
                .iter()
                .find(|w| w.tag == "default" || tags.contains(&w.tag))
                .is_some_and(|w| w.weight > 0)),
            "{} rolls nothing",
            b.name
        );
    }
}

#[test]
fn real_waystone_mods_roll_only_on_waystones() {
    assert_only_on_class("Map", |t| t == "map" || t.starts_with("map_key"), (3, 3));
    if let Some((_, engine)) = real() {
        assert!(
            engine
                .data()
                .bases
                .iter()
                .any(|b| b.name == "Waystone (Tier 16)")
        );
    }
}

#[test]
fn real_tablet_mods_roll_only_on_tablets() {
    assert_only_on_class(
        "TowerAugmentation",
        |t| t == "tower_augment" || t.starts_with("tower_augment_"),
        (2, 2),
    );
    if let Some((_, engine)) = real() {
        let names: Vec<&str> = engine
            .data()
            .bases
            .iter()
            .filter(|b| b.class == "TowerAugmentation")
            .map(|b| b.name.as_str())
            .collect();
        assert!(names.contains(&"Ritual Tablet"), "{names:?}");
    }
}

/// The currencies (no omens, no essences) a class can use, by id.
fn usable_currencies(engine: &Engine, class: &str) -> Vec<String> {
    let base = engine
        .data()
        .bases
        .iter()
        .find(|b| b.class == class)
        .unwrap_or_else(|| panic!("no {class} base"));
    let mut ids: Vec<String> = engine
        .data()
        .methods
        .iter()
        .filter(|m| !m.id.contains("essence") && !m.id.contains('+'))
        .filter(|m| engine.usable_on(&base.id, &m.id))
        .map(|m| m.id.clone())
        .collect();
    ids.sort();
    ids
}

/// Waystones and tablets: the orbs that make or change rares and Divine are usable; the
/// Fracturing Orb, Hinekora's Lock-independent bones and every desecration method are not.
#[test]
fn real_waystones_and_tablets_use_exactly_these_currencies() {
    let Some((_, engine)) = real() else { return };
    let expected = [
        "alchemy",
        "annul",
        "augment",
        "chaos",
        "divine",
        "exalt",
        "greater_augment",
        "greater_chaos",
        "greater_exalt",
        "greater_regal",
        "greater_transmute",
        "hinekora",
        "perfect_augment",
        "perfect_chaos",
        "perfect_exalt",
        "perfect_regal",
        "perfect_transmute",
        "regal",
        "transmute",
    ];
    for class in ["Map", "TowerAugmentation"] {
        let got = usable_currencies(&engine, class);
        assert_eq!(got, expected, "{class}");
        assert!(!got.iter().any(|id| id == "fracturing"), "{class}");
    }
    // No bone or desecration method of the data applies to them, essences included.
    let base = engine
        .data()
        .bases
        .iter()
        .find(|b| b.class == "Map")
        .unwrap();
    for m in &engine.data().methods {
        let desecrates = m.effects.iter().any(|e| {
            matches!(
                e,
                crafting::data::Effect::AddRandom {
                    pool: ModKind::Desecrated,
                    ..
                }
            )
        });
        if desecrates {
            assert!(!engine.usable_on(&base.id, &m.id), "{} on a waystone", m.id);
        }
    }
}
