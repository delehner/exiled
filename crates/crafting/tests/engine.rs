//! Exact probabilities of single steps on the SYNTHETIC dataset (tests/fixtures/synthetic.json,
//! made-up numbers), checked against values worked out by hand.

use crafting::{Blocked, Engine, Item, ItemMod, Rarity, Requirement, Target};

fn engine() -> Engine {
    Engine::from_json(include_str!("fixtures/synthetic.json")).expect("synthetic data is valid")
}

fn m(id: &str) -> ItemMod {
    ItemMod {
        id: id.into(),
        values: Vec::new(),
        fractured: false,
        desecrated: false,
    }
}

fn item(rarity: Rarity, mods: &[&str]) -> Item {
    Item {
        base: "iron_ring".into(),
        item_level: 50,
        rarity,
        mods: mods.iter().map(|id| m(id)).collect(),
    }
}

fn target(reqs: Vec<Requirement>) -> Target {
    Target {
        base: "iron_ring".into(),
        requirements: reqs,
    }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} != {b}");
}

fn chance(list: &[crafting::ModChance], id: &str) -> f64 {
    list.iter()
        .find(|c| c.id == id)
        .map_or(0.0, |c| c.probability)
}

#[test]
fn pool_gates_by_item_level_tags_and_weights() {
    let e = engine();
    // Magic, no mods: every ring mod; the weapon-only and essence-only mods never appear.
    // Weights 100+50+100 (prefixes) + 100+100+50 (suffixes) = 500.
    let pool = e.pool(&item(Rarity::Magic, &[]), 0).unwrap();
    assert_eq!(pool.len(), 6);
    close(chance(&pool, "life_t1"), 50.0 / 500.0);
    close(chance(&pool, "fire_t1"), 100.0 / 500.0);
    assert_eq!(chance(&pool, "phys_t1"), 0.0);
    assert_eq!(chance(&pool, "ess_life"), 0.0);

    // Item level 30 drops life_t1 (level 40).
    let mut low = item(Rarity::Magic, &[]);
    low.item_level = 30;
    let pool = e.pool(&low, 0).unwrap();
    assert_eq!(chance(&pool, "life_t1"), 0.0);
    close(chance(&pool, "life_t2"), 100.0 / 450.0);

    // On a sword only the weapon mod rolls.
    let sword = Item {
        base: "short_sword".into(),
        ..item(Rarity::Magic, &[])
    };
    let pool = e.pool(&sword, 0).unwrap();
    assert_eq!(pool.len(), 1);
    close(chance(&pool, "phys_t1"), 1.0);
}

#[test]
fn group_exclusivity_includes_multi_group_mods() {
    let e = engine();
    // Fire res taken: the hybrid (FireRes + ColdRes) can't roll, cold can.
    let pool = e.pool(&item(Rarity::Rare, &["fire_t1"]), 0).unwrap();
    assert_eq!(chance(&pool, "hybrid_res"), 0.0);
    assert_eq!(chance(&pool, "fire_t1"), 0.0);
    assert!(chance(&pool, "cold_t1") > 0.0);
}

#[test]
fn transmute_with_tier_and_value_threshold() {
    let e = engine();
    // life_t1 is 50/500; its roll 20..=29 is >= 25 half the time.
    let t = target(vec![Requirement::group("Life").max_tier(1).min_value(25)]);
    let step = e
        .step(&Item::normal("iron_ring", 50), "transmute", Some(&t))
        .unwrap();
    assert_eq!(step.blocked, None);
    close(step.p_hit.unwrap(), 0.1 * 0.5);
    close(chance(&step.added, "life_t1"), 0.1);
    let total: f64 = step.added.iter().map(|c| c.probability).sum();
    close(total, 1.0);
}

#[test]
fn augment_only_fills_the_free_affix() {
    let e = engine();
    let step = e
        .step(&item(Rarity::Magic, &["life_t2"]), "augment", None)
        .unwrap();
    // Suffixes only: fire 100, cold 100, hybrid 50.
    close(chance(&step.added, "fire_t1"), 0.4);
    close(chance(&step.added, "cold_t1"), 0.4);
    close(chance(&step.added, "hybrid_res"), 0.2);
    assert_eq!(step.p_hit, None);
}

#[test]
fn chaos_removes_one_then_adds_one() {
    let e = engine();
    // Remove mana (1/2): pool 100+50+100 prefixes + fire 100 (hybrid blocked by cold) = 350.
    // Remove cold (1/2): pool 100+50 prefixes + 100+100+50 suffixes = 400.
    let t = target(vec![Requirement::group("Life").max_tier(1)]);
    let step = e
        .step(
            &item(Rarity::Rare, &["mana_t1", "cold_t1"]),
            "chaos",
            Some(&t),
        )
        .unwrap();
    close(step.p_hit.unwrap(), 0.5 * (50.0 / 350.0 + 50.0 / 400.0));
    close(step.p_hit.unwrap(), 15.0 / 112.0);
}

#[test]
fn min_mod_level_and_affix_side() {
    let e = engine();
    // Greater exalt (level >= 35): only life_t1 qualifies.
    let step = e
        .step(
            &item(Rarity::Rare, &["mana_t1", "cold_t1"]),
            "greater_exalt",
            None,
        )
        .unwrap();
    close(chance(&step.added, "life_t1"), 1.0);

    // Omen of Sinistral Exaltation: prefixes only (mana taken): life_t2 100, life_t1 50.
    let step = e
        .step(
            &item(Rarity::Rare, &["mana_t1", "fire_t1"]),
            "sinistral_exalt",
            None,
        )
        .unwrap();
    close(chance(&step.added, "life_t1"), 1.0 / 3.0);
    close(chance(&step.added, "life_t2"), 2.0 / 3.0);
}

#[test]
fn essence_adds_its_mod_and_upgrades_to_rare() {
    let e = engine();
    let any_life = target(vec![Requirement::group("Life")]);
    let good_life = target(vec![Requirement::group("Life").max_tier(2)]);
    let magic = item(Rarity::Magic, &["mana_t1"]);
    let step = e.step(&magic, "essence_body", Some(&any_life)).unwrap();
    close(step.p_hit.unwrap(), 1.0);
    close(chance(&step.added, "ess_life"), 1.0);
    let step = e.step(&magic, "essence_body", Some(&good_life)).unwrap();
    close(step.p_hit.unwrap(), 0.0);

    // Already has a Life mod.
    let step = e
        .step(&item(Rarity::Magic, &["life_t2"]), "essence_body", None)
        .unwrap();
    assert_eq!(step.blocked, Some(Blocked::GuaranteedTaken));

    // Perfect essence: removes one of the two, then adds the essence mod.
    let step = e
        .step(
            &item(Rarity::Rare, &["fire_t1", "cold_t1"]),
            "perfect_essence_body",
            Some(&any_life),
        )
        .unwrap();
    close(step.p_hit.unwrap(), 1.0);
}

#[test]
fn blocked_methods() {
    let e = engine();
    let full = item(Rarity::Rare, &["life_t2", "mana_t1", "fire_t1", "cold_t1"]);
    // Only 2 prefix groups and the suffix groups are all taken (hybrid blocked): nothing can roll.
    let step = e.step(&full, "exalt", None).unwrap();
    assert_eq!(step.blocked, Some(Blocked::NothingToDo));
    let step = e.step(&full, "transmute", None).unwrap();
    assert_eq!(step.blocked, Some(Blocked::Rarity));
    let step = e.step(&item(Rarity::Rare, &[]), "chaos", None).unwrap();
    assert_eq!(step.blocked, Some(Blocked::NotEnoughMods));
    let step = e
        .step(
            &item(Rarity::Magic, &["life_t2", "fire_t1"]),
            "augment",
            None,
        )
        .unwrap();
    assert_eq!(step.blocked, Some(Blocked::NoFreeAffix));
}

#[test]
fn annulment_never_removes_fractured_mods() {
    let e = engine();
    let mut it = item(Rarity::Rare, &["mana_t1", "cold_t1"]);
    it.mods[0].fractured = true;
    let keeps_mana = target(vec![Requirement::group("Mana")]);
    let keeps_cold = target(vec![Requirement::group("ColdRes")]);
    close(
        e.step(&it, "annul", Some(&keeps_mana))
            .unwrap()
            .p_hit
            .unwrap(),
        1.0,
    );
    close(
        e.step(&it, "annul", Some(&keeps_cold))
            .unwrap()
            .p_hit
            .unwrap(),
        0.0,
    );
}

#[test]
fn alchemy_distribution_sums_to_one() {
    let e = engine();
    let any = target(Vec::new());
    let step = e
        .step(&Item::normal("iron_ring", 50), "alchemy", Some(&any))
        .unwrap();
    close(step.p_hit.unwrap(), 1.0);
    // Each mod appears at most once per item, so each chance is in [0, 1].
    assert!(
        step.added
            .iter()
            .all(|c| c.probability > 0.0 && c.probability <= 1.0 + 1e-12)
    );
    // At most 2 prefix groups can roll on a ring here, so both appear with certainty.
    let life: f64 = chance(&step.added, "life_t1") + chance(&step.added, "life_t2");
    close(life, 1.0);
    close(chance(&step.added, "mana_t1"), 1.0);
}

#[test]
fn step_all_lists_every_method() {
    let e = engine();
    let all = e.step_all(&Item::normal("iron_ring", 50), None).unwrap();
    assert_eq!(all.len(), e.data().methods.len());
    let usable: Vec<&str> = all
        .iter()
        .filter(|s| s.blocked.is_none())
        .map(|s| s.method.as_str())
        .collect();
    assert_eq!(usable, ["transmute", "alchemy"]);
}

#[test]
fn rolled_values_are_checked() {
    let e = engine();
    let t = target(vec![Requirement::group("Life").min_value(25)]);
    let mut it = item(Rarity::Magic, &["life_t1"]);
    it.mods[0].values = vec![27];
    // Augment adds a suffix; the existing Life roll (27) already meets the target.
    close(
        e.step(&it, "augment", Some(&t)).unwrap().p_hit.unwrap(),
        1.0,
    );
    it.mods[0].values = vec![21];
    close(
        e.step(&it, "augment", Some(&t)).unwrap().p_hit.unwrap(),
        0.0,
    );
}
