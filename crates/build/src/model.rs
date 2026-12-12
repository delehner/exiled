use std::collections::BTreeMap;

use item_parser::Item;
use serde::Serialize;

/// A build as exported by Path of Building (PoE 2): the `<PathOfBuilding2>` document.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Build {
    /// Character level (`<Build level>`).
    pub level: Option<u32>,
    /// Class name (`<Build className>`), e.g. "Witch".
    pub class_name: Option<String>,
    /// Ascendancy name (`<Build ascendClassName>`); `None` when PoB says "None".
    pub ascendancy: Option<String>,
    /// Game version the build targets (`<Build targetVersion>`), e.g. "0_1".
    pub target_version: Option<String>,
    /// 1-based index of the main skill group in the active skill set
    /// (`<Build mainSocketGroup>`).
    pub main_socket_group: Option<usize>,
    pub tree: Tree,
    pub skills: Skills,
    pub items: Items,
    pub config: Config,
}

impl Build {
    /// The passive tree spec PoB had selected when the code was exported.
    pub fn active_tree_spec(&self) -> Option<&TreeSpec> {
        self.tree.active_spec()
    }

    /// The skill set PoB had selected when the code was exported.
    pub fn active_skill_set(&self) -> Option<&SkillSet> {
        self.skills.active_set()
    }

    /// The item set PoB had selected when the code was exported.
    pub fn active_item_set(&self) -> Option<&ItemSet> {
        self.items.active_set()
    }
}

/// `<Tree activeSpec>`: one or more passive tree specs (e.g. one per levelling stage).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Tree {
    /// 1-based index into `specs` (PoB's `activeSpec`).
    pub active_spec: Option<usize>,
    pub specs: Vec<TreeSpec>,
}

impl Tree {
    pub fn active_spec(&self) -> Option<&TreeSpec> {
        match self.active_spec {
            Some(index) => index.checked_sub(1).and_then(|i| self.specs.get(i)),
            None => self.specs.first(),
        }
    }
}

/// `<Spec>`: one allocation of the passive tree.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TreeSpec {
    pub title: Option<String>,
    /// Passive tree data version (`treeVersion`), e.g. "0_1".
    pub tree_version: Option<String>,
    /// PoB's class index for this tree version (`classId`).
    pub class_id: Option<u32>,
    /// PoB's ascendancy index within the class (`ascendClassId`); 0 means none.
    pub ascend_class_id: Option<u32>,
    /// Allocated passive node ids (`nodes`), in the order PoB wrote them (sorted).
    pub nodes: Vec<u32>,
    /// Nodes allocated to a weapon set (`<WeaponSet1 nodes>`, `<WeaponSet2 nodes>`).
    pub weapon_sets: BTreeMap<u32, Vec<u32>>,
    /// Jewels socketed in the tree (`<Sockets><Socket nodeId itemId>`): node id → item id.
    pub jewel_sockets: BTreeMap<u32, u32>,
    /// Legacy official tree URL PoB still writes (`<URL>`), if any.
    pub url: Option<String>,
}

/// `<Skills activeSkillSet>`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Skills {
    /// Id (not index) of the selected skill set.
    pub active_skill_set: Option<u32>,
    pub sets: Vec<SkillSet>,
}

impl Skills {
    pub fn active_set(&self) -> Option<&SkillSet> {
        self.active_skill_set
            .and_then(|id| self.sets.iter().find(|s| s.id == id))
            .or_else(|| self.sets.first())
    }
}

/// `<SkillSet id title>`. Old exports without skill sets are read as one set with id 1.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SkillSet {
    pub id: u32,
    pub title: Option<String>,
    pub groups: Vec<SkillGroup>,
}

/// `<Skill>`: a socket group (an active skill and its supports).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SkillGroup {
    pub label: Option<String>,
    /// Item slot that grants the group, when it comes from an item.
    pub slot: Option<String>,
    /// What grants the group when it is not socketed gems (`source`), e.g.
    /// "Tree:38601", "Item:20:Agony Idol, Absent Amulet" or "Explode".
    pub source: Option<String>,
    pub enabled: bool,
    /// 1-based index of the main active skill within the group.
    pub main_active_skill: Option<u32>,
    pub gems: Vec<Gem>,
}

/// `<Gem>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Gem {
    /// Display name (`nameSpec`), e.g. "Fireball"; the skill id when PoB saved no name
    /// (non-gem skills such as "EnemyExplode").
    pub name: String,
    /// Granted effect id (`skillId`), e.g. "FireballPlayer".
    pub skill_id: Option<String>,
    /// Game metadata id (`gemId`), e.g. "Metadata/Items/Gem/SkillGemFireball".
    pub gem_id: Option<String>,
    pub level: Option<u32>,
    pub quality: Option<u32>,
    pub enabled: bool,
    /// Support gem. PoB does not save this flag; it is inferred from the ids
    /// (`Metadata/Items/Gem/SupportGem...` or a `Support...` skill id).
    pub support: bool,
}

/// `<Items activeItemSet>`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Items {
    /// Id (not index) of the selected item set.
    pub active_item_set: Option<u32>,
    /// Every item in the build, by PoB item id. Item sets reference these ids.
    pub items: BTreeMap<u32, BuildItem>,
    pub sets: Vec<ItemSet>,
}

impl Items {
    pub fn active_set(&self) -> Option<&ItemSet> {
        self.active_item_set
            .and_then(|id| self.sets.iter().find(|s| s.id == id))
            .or_else(|| self.sets.first())
    }

    /// The item equipped in `slot` (e.g. "Body Armour") in the given set.
    pub fn in_slot(&self, set: &ItemSet, slot: &str) -> Option<&BuildItem> {
        set.slots
            .iter()
            .find(|s| s.name == slot)
            .and_then(|s| self.items.get(&s.item_id))
    }
}

/// `<Item id>`: PoB's own item text plus, when it converts cleanly, our parsed model.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildItem {
    pub id: u32,
    /// Item text as PoB stored it (PoB format, not the game's clipboard format), with each
    /// line trimmed and blank lines removed.
    pub raw: String,
    /// The item parsed with `item_parser` after converting PoB's text to the game layout.
    /// `None` when the conversion or the parser failed; `raw` is always kept.
    pub parsed: Option<Item>,
}

/// `<ItemSet id title>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ItemSet {
    pub id: u32,
    pub title: Option<String>,
    /// Equipped slots (empty slots are left out).
    pub slots: Vec<SlotItem>,
}

/// `<Slot name itemId>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SlotItem {
    /// PoB slot name, e.g. "Weapon 1", "Body Armour", "Ring 2", "Flask 1".
    pub name: String,
    pub item_id: u32,
}

/// `<Config activeConfigSet>`: the calculation options (enemy, buffs, conditions).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Config {
    pub active_config_set: Option<u32>,
    pub sets: Vec<ConfigSet>,
}

/// `<ConfigSet id title>`. Only non-default inputs are present in the export.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ConfigSet {
    pub id: u32,
    pub title: Option<String>,
    pub inputs: BTreeMap<String, ConfigValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ConfigValue {
    Number(f64),
    Boolean(bool),
    String(String),
}
