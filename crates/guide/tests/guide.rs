use domain::{GemAction, GuideStep, GuideStepKind};
use guide::{TreeData, position, steps};

fn real_build() -> build::Build {
    let code = include_str!("../../build/tests/fixtures/real_0_5_0.code");
    build::decode(code).expect("real fixture decodes")
}

fn synthetic_build() -> build::Build {
    build::parse_xml(include_str!("fixtures/synthetic_levelling.xml")).expect("synthetic build")
}

fn synthetic_tree() -> TreeData {
    TreeData::from_json(include_bytes!("fixtures/synthetic_tree.json")).expect("synthetic tree")
}

fn passive_nodes(steps: &[GuideStep]) -> Vec<Vec<u32>> {
    steps
        .iter()
        .filter_map(|s| match &s.kind {
            GuideStepKind::Passives { nodes } => Some(nodes.clone()),
            _ => None,
        })
        .collect()
}

fn texts(steps: &[GuideStep], pick: fn(&GuideStepKind) -> bool) -> Vec<&str> {
    steps
        .iter()
        .filter(|s| pick(&s.kind))
        .map(|s| s.text.as_str())
        .collect()
}

#[test]
fn real_build_has_passive_gem_and_gear_steps_without_tree_data() {
    let build = real_build();
    let steps = steps(&build, None);
    let passives = passive_nodes(&steps);
    assert_eq!(passives.len(), 1, "one stage, one unordered step");
    assert_eq!(passives[0].len(), build.tree.specs[0].nodes.len());
    let passive = steps
        .iter()
        .find(|s| matches!(s.kind, GuideStepKind::Passives { .. }))
        .unwrap();
    assert!(
        passive.text.contains(guide::NO_TREE_LABEL),
        "{}",
        passive.text
    );
    assert_eq!(passive.level, build.level);

    let gems = texts(&steps, |k| matches!(k, GuideStepKind::Gem { .. }));
    assert!(gems.iter().any(|t| t.starts_with("Add ")), "{gems:?}");

    let gear: Vec<&GuideStep> = steps
        .iter()
        .filter(|s| matches!(s.kind, GuideStepKind::Gear { .. }))
        .collect();
    assert!(!gear.is_empty());
    for step in &gear {
        let GuideStepKind::Gear { target } = &step.kind else {
            unreachable!()
        };
        assert!(target.slot().is_some());
        // One item set: the finished build, every item a long-term goal with a level.
        assert!(step.text.starts_with("Goal: "), "{}", step.text);
        assert!(step.level.is_some(), "{}", step.text);
    }

    // Ordered by level, ids unique.
    let mut ids: Vec<&str> = steps.iter().map(|s| s.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), steps.len());
}

#[test]
fn synthetic_build_orders_passives_by_shortest_path() {
    let steps = steps(&synthetic_build(), Some(&synthetic_tree()));
    assert_eq!(
        passive_nodes(&steps),
        [
            vec![101, 102],
            vec![103],
            vec![104],
            vec![110, 111],
            vec![300]
        ]
    );
    // Ids name the stage and the node the step heads for, not its position.
    let ids: Vec<&str> = steps
        .iter()
        .filter(|s| matches!(s.kind, GuideStepKind::Passives { .. }))
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(ids, ["p0-n102", "p0-t103", "p1-n104", "p1-n111", "p1-u"]);
    let passives = texts(&steps, |k| matches!(k, GuideStepKind::Passives { .. }));
    assert_eq!(passives[0], "Allocate Alpha (2 points)");
    assert_eq!(passives[1], "Allocate 1 small passive: Life");
    assert_eq!(passives[2], "Allocate Beta (1 point)");
    assert_eq!(passives[3], "Allocate keystone Gamma (2 points)");
    assert!(passives[4].contains("order unknown"), "{}", passives[4]);

    let ascendancy: Vec<&GuideStep> = steps
        .iter()
        .filter(|s| matches!(s.kind, GuideStepKind::Ascendancy { .. }))
        .collect();
    assert_eq!(ascendancy.len(), 1);
    assert_eq!(
        ascendancy[0].kind,
        GuideStepKind::Ascendancy {
            nodes: vec![201, 202]
        }
    );
    assert_eq!(ascendancy[0].act, Some(2));

    // Levels from the titles: stage 1 ends at 12, stage 2 spans 12..40.
    let levels: Vec<Option<u32>> = steps
        .iter()
        .filter(|s| matches!(s.kind, GuideStepKind::Passives { .. }))
        .map(|s| s.level)
        .collect();
    assert_eq!(levels[..2], [Some(9), Some(12)]);
    assert_eq!(levels[4], Some(40));
}

#[test]
fn synthetic_build_gems_swap_and_add() {
    let steps = steps(&synthetic_build(), None);
    let gems: Vec<(String, GemAction, Option<u32>)> = steps
        .iter()
        .filter_map(|s| match &s.kind {
            GuideStepKind::Gem { name, action } => Some((name.clone(), *action, s.level)),
            _ => None,
        })
        .collect();
    assert_eq!(
        gems,
        [
            ("Fireball".to_string(), GemAction::Add, Some(1)),
            ("Arcane Tempo".to_string(), GemAction::Add, Some(1)),
            ("Fire Infusion".to_string(), GemAction::Swap, Some(12)),
            ("Frost Wall".to_string(), GemAction::Add, Some(12)),
        ]
    );
    assert!(
        texts(&steps, |k| matches!(k, GuideStepKind::Gem { .. })).contains(
            &"Swap support Arcane Tempo for Fire Infusion in Fireball (skills \"Level 12\")"
        )
    );
}

#[test]
fn synthetic_build_gear_per_item_set() {
    let steps = steps(&synthetic_build(), None);
    let gear: Vec<(&str, Option<u32>)> = steps
        .iter()
        .filter(|s| matches!(s.kind, GuideStepKind::Gear { .. }))
        .map(|s| (s.text.as_str(), s.level))
        .collect();
    assert_eq!(
        gear,
        [
            ("Ring 1: Doom Coil (Gold Ring) (gear \"Default\")", Some(8)),
            (
                "Goal: Body Armour: Simple Robe (gear \"Level 30\")",
                Some(30)
            ),
        ]
    );
}

#[test]
fn final_items_without_a_level_requirement_are_goals_at_the_build_level() {
    let xml = r#"<PathOfBuilding2><Build level="70" className="Tester"/>
        <Items activeItemSet="1"><Item id="1">
            Rarity: RARE
            Grim Coil
            Gold Ring
            Item Level: 30
            Implicits: 0
            +40 to maximum Life
        </Item><ItemSet id="1"><Slot name="Ring 1" itemId="1"/></ItemSet></Items>
        </PathOfBuilding2>"#;
    let build = build::parse_xml(xml).unwrap();
    let steps = steps(&build, None);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].level, Some(70));
    assert_eq!(steps[0].text, "Goal: Ring 1: Grim Coil (Gold Ring)");
}

#[test]
fn position_follows_the_level() {
    let steps = steps(&synthetic_build(), Some(&synthetic_tree()));
    let start = position(&steps, None, None);
    assert_eq!(start.done, 0);
    assert_eq!(start.next.len(), guide::NEXT_STEPS);
    let at_30 = position(&steps, Some(30), Some("The Grelwood"));
    assert!(at_30.done > 0);
    assert!(
        at_30.next.iter().all(|s| s.level.is_none_or(|l| l >= 30)),
        "{:?}",
        at_30.next
    );
    assert_eq!(at_30.area.as_deref(), Some("The Grelwood"));
}

#[test]
fn build_without_tree_or_item_set_gives_steps_without_error() {
    let xml = r#"<PathOfBuilding2><Build level="10" className="Monk"/></PathOfBuilding2>"#;
    let build = build::parse_xml(xml).unwrap();
    assert!(steps(&build, None).is_empty());
    assert!(steps(&build, Some(&synthetic_tree())).is_empty());

    let xml = r#"<PathOfBuilding2><Build level="10" className="Tester"/>
        <Tree><Spec classId="0" nodes="101,102"/></Tree></PathOfBuilding2>"#;
    let build = build::parse_xml(xml).unwrap();
    let steps = steps(&build, Some(&synthetic_tree()));
    assert!(
        steps
            .iter()
            .all(|s| !matches!(s.kind, GuideStepKind::Gear { .. }))
    );
    assert_eq!(passive_nodes(&steps), [vec![101, 102]]);
}

#[test]
fn nodes_missing_from_the_tree_data_are_kept_unordered() {
    let xml = r#"<PathOfBuilding2><Build level="10" className="Tester"/>
        <Tree><Spec classId="0" nodes="101,999"/></Tree></PathOfBuilding2>"#;
    let build = build::parse_xml(xml).unwrap();
    let steps = steps(&build, Some(&synthetic_tree()));
    assert_eq!(passive_nodes(&steps), [vec![101], vec![999]]);
}

/// With the real tree (generate it with `gen-passive-tree`, see data/passive-tree/README.md):
/// `EXILED_PASSIVE_TREE=data/passive-tree/passive-tree-….json cargo test -p guide -- --ignored`.
#[test]
#[ignore = "needs the generated passive tree file (EXILED_PASSIVE_TREE)"]
fn real_build_with_real_tree() {
    let path = std::env::var("EXILED_PASSIVE_TREE").expect("EXILED_PASSIVE_TREE");
    let manifest =
        guide::Manifest::from_json(include_str!("../../../data/passive-tree/manifest.json"))
            .unwrap();
    let bytes = std::fs::read(path).unwrap();
    let tree = TreeData::from_verified_bytes(&bytes, &manifest).unwrap();
    let build = real_build();
    let steps = steps(&build, Some(&tree));
    let passives = passive_nodes(&steps);
    let total: usize = passives.iter().map(Vec::len).sum::<usize>()
        + steps
            .iter()
            .filter_map(|s| match &s.kind {
                GuideStepKind::Ascendancy { nodes } => Some(nodes.len()),
                _ => None,
            })
            .sum::<usize>();
    // Class and ascendancy starts are free: PoB lists them, the guide does not.
    let free = build.tree.specs[0]
        .nodes
        .iter()
        .filter(|id| {
            tree.node(**id).is_some_and(|n| {
                matches!(
                    n.kind,
                    guide::tree::NodeKind::ClassStart | guide::tree::NodeKind::AscendancyStart
                )
            })
        })
        .count();
    assert_eq!(total + free, build.tree.specs[0].nodes.len());
    assert!(passives.len() > 10, "one step per notable");
    for step in steps
        .iter()
        .filter(|s| !matches!(s.kind, GuideStepKind::Gem { .. }))
        .take(12)
    {
        println!("{:?} {}", step.level, step.text);
    }
    assert!(
        steps
            .iter()
            .all(|s| !s.text.contains("order unknown") || s.text.contains("not connected")),
    );

    // Connected: every passive step starts next to the class start or an earlier node.
    let mut allocated: std::collections::BTreeSet<u32> = build.tree.specs[0]
        .nodes
        .iter()
        .copied()
        .filter(|id| {
            tree.node(*id)
                .is_some_and(|n| n.kind == guide::tree::NodeKind::ClassStart)
        })
        .collect();
    for nodes in &passives {
        for id in nodes {
            let node = tree.node(*id).unwrap();
            assert!(
                node.links.iter().any(|l| allocated.contains(l)),
                "{} is not connected to what came before",
                node.name
            );
            allocated.insert(*id);
        }
    }
    // Life and defence early: at least two of the first five notables, and the first two
    // are life, defence or damage.
    let destinations: Vec<&guide::tree::Node> = passives
        .iter()
        .filter_map(|nodes| nodes.last().and_then(|id| tree.node(*id)))
        .filter(|n| n.kind == guide::tree::NodeKind::Notable)
        .collect();
    let defensive = |n: &&&guide::tree::Node| n.has_tag("life") || n.has_tag("defence");
    assert!(destinations.iter().take(5).filter(defensive).count() >= 2);
    assert!(
        destinations
            .iter()
            .take(2)
            .all(|n| defensive(&n) || n.has_tag("damage")),
        "the first notables are life, defence or damage"
    );
    // Deterministic.
    assert_eq!(guide::steps(&build, Some(&tree)), steps);

    // The in-game Build Planner file names every allocated node by GGG's string id.
    let file = guide::build_file::BuildFile::from_build(&build, &tree).unwrap();
    assert_eq!(file.passives.len(), build.tree.specs[0].nodes.len());
    assert!(file.passives.iter().all(|p| !p.id.is_empty()));
    assert!(
        file.ascendancy
            .as_deref()
            .is_some_and(|a| a.starts_with("Mercenary")),
        "{:?}",
        file.ascendancy
    );
    println!("{}", file.file_name());
}

#[test]
fn build_file_for_the_in_game_build_planner() {
    use guide::build_file::BuildFile;
    let file = BuildFile::from_build(&synthetic_build(), &synthetic_tree()).unwrap();
    assert_eq!(file.file_name(), "Testmaster Fireball.build");
    let json: serde_json::Value = serde_json::from_str(&file.to_json()).unwrap();
    let passives: Vec<serde_json::Value> = [101, 102, 103, 104, 110, 111, 201, 202, 300]
        .into_iter()
        .map(|id: u32| serde_json::json!({ "id": format!("test_{id}"), "weapon_set": 0 }))
        .collect();
    assert_eq!(
        json,
        serde_json::json!({
            "name": "Testmaster Fireball",
            "ascendancy": "Tester1",
            "passives": passives,
            "skills": [],
            "inventory_slots": [],
        })
    );

    // Weapon set passives carry their set; unknown nodes are left out.
    let xml = r#"<PathOfBuilding2><Build level="10" className="Tester"/>
        <Tree><Spec classId="0" nodes="100,101,102,999">
            <WeaponSet2 nodes="102"/>
        </Spec></Tree></PathOfBuilding2>"#;
    let build = build::parse_xml(xml).unwrap();
    let file = BuildFile::from_build(&build, &synthetic_tree()).unwrap();
    assert_eq!(file.ascendancy, None);
    assert_eq!(file.name, "Tester");
    let passives: Vec<(&str, u32)> = file
        .passives
        .iter()
        .map(|p| (p.id.as_str(), p.weapon_set))
        .collect();
    assert_eq!(
        passives,
        [("test_100", 0), ("test_101", 0), ("test_102", 2)]
    );
    assert!(!file.to_json().contains("\"ascendancy\""));
}

#[test]
fn build_file_needs_a_tree_with_game_ids() {
    use guide::build_file::{BuildFile, BuildFileError};
    let xml = r#"<PathOfBuilding2><Build level="10" className="Tester"/></PathOfBuilding2>"#;
    let build = build::parse_xml(xml).unwrap();
    assert_eq!(
        BuildFile::from_build(&build, &synthetic_tree()),
        Err(BuildFileError::NoTree)
    );
    let xml = r#"<PathOfBuilding2><Build level="10" className="Tester"/>
        <Tree><Spec classId="0" nodes="999"/></Tree></PathOfBuilding2>"#;
    let build = build::parse_xml(xml).unwrap();
    assert_eq!(
        BuildFile::from_build(&build, &synthetic_tree()),
        Err(BuildFileError::NoGameIds)
    );
}

/// Every step's code says, in the overlay's English catalog, exactly the step's English text.
#[test]
fn step_messages_render_the_english_text() {
    let catalog = domain::catalog::english();
    let tree = synthetic_tree();
    for steps in [
        steps(&real_build(), None),
        steps(&synthetic_build(), None),
        steps(&synthetic_build(), Some(&tree)),
    ] {
        for step in &steps {
            let message = step.message.as_ref().expect("every step has a code");
            let rendered = domain::catalog::render(message, &catalog)
                .unwrap_or_else(|| panic!("unknown code in {message:?}"));
            assert_eq!(rendered, step.text);
        }
    }
}
