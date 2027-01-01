//! The held items of a process: each game states its rows, and every reader
//! asks one [`HeldItemCatalog`].
//!
//! The authored form is [`AuthoredHeldItems`] (the `held_items` schema): a map
//! from the id to the fields that the item states. [`HeldItemRows::lower`]
//! applies `like` and gives the runtime [`HeldItemSpec`] of each row.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use bevy::prelude::{Res, Resource, World};
use serde::{Deserialize, Deserializer};

use crate::brain::action_set::{
    AimAssist, Discharge, HeldItemSpec, HeldUseBehavior, MeleeActionSpec, ProjectileFlight, ProjectileLaunchSpec,
    RangedActionSpec, RangedCharge, RangedStyle,
};

#[cfg(feature = "content_pack")]
pub mod content_schema;

/// The start of the id of each base that the engine ships for `like`.
pub const ENGINE_ID_PREFIX: &str = "engine.";

/// A field that a row states. Absent, the row keeps what its `like` has.
type Stated<T> = Option<T>;

fn stated<'de, D: Deserializer<'de>, T: Deserialize<'de>>(field: D) -> Result<Stated<T>, D::Error> {
    T::deserialize(field).map(Some)
}

/// The held items of one file, by id.
pub type AuthoredHeldItems = BTreeMap<String, AuthoredHeldItem>;

/// One held item as a file states it. `()` is a thing to carry and throw.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AuthoredHeldItem {
    /// The row whose fields this one starts from: a row of the same pack, or
    /// a base of the engine (`engine.sword`). That row can have no `like`.
    #[serde(deserialize_with = "stated")]
    pub like: Stated<String>,
    /// The swing that the item gives. `None` takes away the swing of `like`.
    #[serde(deserialize_with = "stated")]
    pub melee: Stated<Option<MeleeActionSpec>>,
    /// The shot that the item gives. The fields it states replace those of
    /// the shot of `like`; `None` takes that shot away.
    #[serde(deserialize_with = "stated")]
    pub ranged: Stated<Option<AuthoredRanged>>,
    /// What a plain attack does with the item.
    #[serde(deserialize_with = "stated")]
    pub use_behavior: Stated<HeldUseBehavior>,
    /// Verb to a move of the holder, while the item is in the hand.
    #[serde(deserialize_with = "stated")]
    pub rebinds: Stated<BTreeMap<String, String>>,
    /// The `selector` of the script that takes the use of the item. With it,
    /// `use_behavior` is `System` if no other is stated. An item with no
    /// `script` goes to the script whose selector is the item's id.
    #[serde(deserialize_with = "stated")]
    pub script: Stated<String>,
}

/// A shot as a file states it: [`RangedActionSpec`], each field optional.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AuthoredRanged {
    #[serde(deserialize_with = "stated")]
    pub style: Stated<RangedStyle>,
    /// Needed when no `like` gives a shot.
    #[serde(deserialize_with = "stated")]
    pub speed: Stated<f32>,
    /// Needed when no `like` gives a shot.
    #[serde(deserialize_with = "stated")]
    pub damage: Stated<i32>,
    #[serde(deserialize_with = "stated")]
    pub flight: Stated<Option<ProjectileFlight>>,
    #[serde(deserialize_with = "stated")]
    pub visual: Stated<Option<String>>,
    #[serde(deserialize_with = "stated")]
    pub charge: Stated<Option<RangedCharge>>,
    #[serde(deserialize_with = "stated")]
    pub launch: Stated<Option<ProjectileLaunchSpec>>,
    #[serde(deserialize_with = "stated")]
    pub refire_s: Stated<f32>,
    #[serde(deserialize_with = "stated")]
    pub aim_assist: Stated<Option<AimAssist>>,
    #[serde(deserialize_with = "stated")]
    pub discharge: Stated<Option<Discharge>>,
    #[serde(deserialize_with = "stated")]
    pub max_live: Stated<Option<u8>>,
}

impl AuthoredRanged {
    /// This shot over `base`, or the name of a field that neither states.
    fn over(&self, base: Option<&RangedActionSpec>) -> Result<RangedActionSpec, &'static str> {
        let Self { style, speed, damage, flight, visual, charge, launch, refire_s, aim_assist, discharge, max_live } = self.clone();
        let mut shot = match base {
            Some(base) => base.clone(),
            None => RangedActionSpec::new(RangedStyle::default(), speed.ok_or("speed")?, damage.ok_or("damage")?),
        };
        fn put<T>(field: &mut T, stated: Stated<T>) {
            if let Some(value) = stated {
                *field = value;
            }
        }
        put(&mut shot.style, style);
        put(&mut shot.speed, speed);
        put(&mut shot.damage, damage);
        put(&mut shot.flight, flight);
        put(&mut shot.visual, visual);
        put(&mut shot.charge, charge);
        put(&mut shot.launch, launch);
        put(&mut shot.refire_s, refire_s);
        put(&mut shot.aim_assist, aim_assist);
        put(&mut shot.discharge, discharge);
        put(&mut shot.max_live, max_live);
        Ok(shot)
    }
}

impl AuthoredHeldItem {
    fn over(&self, id: &str, base: &HeldItemSpec) -> Result<HeldItemSpec, String> {
        let Self { like: _, melee, ranged, use_behavior, rebinds, script } = self;
        Ok(HeldItemSpec {
            id: id.to_owned(),
            melee: melee.unwrap_or(base.melee),
            ranged: match ranged {
                None => base.ranged.clone(),
                Some(None) => None,
                Some(Some(shot)) => Some(shot.over(base.ranged.as_ref()).map_err(|field| {
                    format!("`ranged` has no `{field}`; state it, or name a gun in `like`")
                })?),
            },
            use_behavior: use_behavior.unwrap_or(if script.is_some() { HeldUseBehavior::UseSystem } else { base.use_behavior }),
            rebinds: rebinds.clone().unwrap_or_else(|| base.rebinds.clone()),
            script: script.clone().or_else(|| base.script.clone()),
        })
    }
}

/// What is wrong with one row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldItemProblem {
    pub item: String,
    pub what: String,
}

impl std::fmt::Display for HeldItemProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the held item `{}`: {}", self.item, self.what)
    }
}

/// Held items by id, with `like` applied: what a game states in a
/// [`HeldItemCatalog`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeldItemRows(BTreeMap<String, HeldItemSpec>);

impl HeldItemRows {
    /// The runtime rows of `authored`, or each problem with it.
    pub fn lower(authored: &AuthoredHeldItems) -> Result<Self, Vec<HeldItemProblem>> {
        let mut rows = BTreeMap::new();
        let mut problems = Vec::new();
        for (id, row) in authored {
            let mut refuse = |what| problems.push(HeldItemProblem { item: id.clone(), what });
            if id.trim().is_empty() || id.starts_with(ENGINE_ID_PREFIX) {
                refuse(format!("an id is not empty and does not start with `{ENGINE_ID_PREFIX}`"));
                continue;
            }
            match base_of(row, authored).and_then(|base| row.over(id, &base)) {
                Ok(spec) => {
                    problems_of(&spec).into_iter().for_each(&mut refuse);
                    rows.insert(id.clone(), spec);
                }
                Err(what) => refuse(what),
            }
        }
        if problems.is_empty() { Ok(Self(rows)) } else { Err(problems) }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &HeldItemSpec)> {
        self.0.iter().map(|(id, spec)| (id.as_str(), spec))
    }
}

impl FromIterator<HeldItemSpec> for HeldItemRows {
    fn from_iter<I: IntoIterator<Item = HeldItemSpec>>(specs: I) -> Self {
        Self(specs.into_iter().map(|spec| (spec.id.clone(), spec)).collect())
    }
}

static ENGINE_BASES: LazyLock<BTreeMap<String, HeldItemSpec>> = LazyLock::new(|| {
    let bases: AuthoredHeldItems = ron::from_str(include_str!("held_items/engine_held_items.ron"))
        .unwrap_or_else(|error| panic!("the engine's held item bases do not parse: {error}"));
    let nothing = HeldItemSpec::default();
    bases
        .into_iter()
        .map(|(id, row)| {
            let spec = row.over(&id, &nothing).unwrap_or_else(|problem| panic!("{problem}"));
            (id, spec)
        })
        .collect()
});

/// The base of the engine that `like` names, if it names one.
pub fn engine_base(like: &str) -> Option<&'static HeldItemSpec> {
    ENGINE_BASES.get(like)
}

/// The row that `row` starts from.
fn base_of(row: &AuthoredHeldItem, authored: &AuthoredHeldItems) -> Result<HeldItemSpec, String> {
    let Some(like) = row.like.as_deref() else {
        return Ok(HeldItemSpec::default());
    };
    if let Some(base) = engine_base(like) {
        return Ok(base.clone());
    }
    let Some(base) = authored.get(like) else {
        let bases = ENGINE_BASES.keys().cloned().collect::<Vec<_>>().join("`, `");
        return Err(format!("`like` names `{like}`, which is no row of this pack; the engine has `{bases}`"));
    };
    if base.like.is_some() {
        return Err(format!("`like` names `{like}`, which has a `like` too; name the row that it copies"));
    }
    base.over(like, &HeldItemSpec::default())
}

/// Each value that the simulation cannot use.
fn problems_of(spec: &HeldItemSpec) -> Vec<String> {
    let mut numbers = Vec::new();
    if let Some(melee) = spec.melee {
        let (windup, active, recover, damage, reach) = melee.timeline();
        numbers.extend([
            ("melee.windup_s", windup),
            ("melee.active_s", active),
            ("melee.recover_s", recover),
            ("melee.damage", damage as f32),
            ("melee.reach_px", reach),
            ("melee.half_height_px", melee.half_height()),
        ]);
    }
    if let Some(ranged) = &spec.ranged {
        numbers.extend([
            ("ranged.speed", ranged.speed),
            ("ranged.damage", ranged.damage as f32),
            ("ranged.refire_s", ranged.refire_s),
        ]);
        if let Some(flight) = &ranged.flight {
            numbers.extend([
                ("ranged.flight.max_lifetime", flight.max_lifetime),
                ("ranged.flight.splash_half_extent", flight.splash_half_extent),
                ("ranged.flight.half_extent.x", flight.half_extent.x),
                ("ranged.flight.half_extent.y", flight.half_extent.y),
            ]);
        }
    }
    let mut problems: Vec<String> = numbers
        .iter()
        .filter(|(_, value)| !(value.is_finite() && *value >= 0.0))
        .map(|(field, value)| format!("`{field}` is {value}; it is finite and not negative"))
        .collect();
    if numbers.contains(&("melee.active_s", 0.0)) {
        problems.push(format!("`melee.active_s` is 0; the swing never hits"));
    }
    if spec.script.as_deref().is_some_and(|script| script.trim().is_empty()) {
        problems.push("`script` is empty; name the selector of a script's `wielded_use` trigger".into());
    }
    for verb in spec.rebinds.keys() {
        if ambition_entity_catalog::verb_family(verb).is_none() {
            let families = ambition_entity_catalog::VERB_FAMILIES.join("`, `");
            problems.push(format!("`rebinds` names `{verb}`, which is no verb; a verb starts with `{families}`"));
        }
    }
    problems
}

/// Each held item that this process can put in a hand.
///
/// An item changes the simulation, so its meaning never depends on the order
/// of providers: a second provider with an id that another states is refused.
/// A clone is cheap, for the values that carry the catalog without a `World`.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct HeldItemCatalog(Arc<Providers>);

#[derive(Clone, Debug, Default, PartialEq)]
struct Providers {
    stated: BTreeMap<String, HeldItemRows>,
    /// Every provider's rows.
    all: BTreeMap<String, HeldItemSpec>,
}

/// The catalog of a composition that states no held item.
static NO_HELD_ITEMS: LazyLock<HeldItemCatalog> = LazyLock::new(HeldItemCatalog::default);

impl HeldItemCatalog {
    /// A catalog of `specs`, for a fixture.
    pub fn of(specs: impl IntoIterator<Item = HeldItemSpec>) -> Self {
        let mut catalog = Self::default();
        catalog.state("fixture", specs.into_iter().collect()).expect("one provider has no rival");
        catalog
    }

    /// The catalog that names no item.
    pub fn empty() -> &'static Self {
        &NO_HELD_ITEMS
    }

    /// State `provider`'s items: they replace what it stated before. An id
    /// that another provider states is refused, and nothing changes.
    pub fn state(&mut self, provider: &str, rows: HeldItemRows) -> Result<(), String> {
        for (other, theirs) in self.0.stated.iter().filter(|(other, _)| *other != provider) {
            if let Some(id) = rows.0.keys().find(|id| theirs.0.contains_key(*id)) {
                return Err(format!("the held item `{id}` of `{provider}` is an item of `{other}`; give it another id"));
            }
        }
        let mut stated = self.0.stated.clone();
        stated.insert(provider.to_owned(), rows);
        let all = stated.values().flat_map(|rows| rows.0.clone()).collect();
        self.0 = Arc::new(Providers { stated, all });
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&HeldItemSpec> {
        self.0.all.get(id)
    }

    /// Each id, sorted.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.0.all.keys().map(String::as_str)
    }

    /// The canonical form, for the identity of the prepared content.
    pub fn deterministic_dump(&self) -> String {
        format!("{:?}", self.0.stated)
    }
}

/// The App's held items, or a catalog that names none when no game states one.
#[derive(bevy::ecs::system::SystemParam)]
pub struct HeldItems<'w>(Option<Res<'w, HeldItemCatalog>>);

impl std::ops::Deref for HeldItems<'_> {
    type Target = HeldItemCatalog;

    fn deref(&self) -> &HeldItemCatalog {
        self.0.as_deref().unwrap_or(HeldItemCatalog::empty())
    }
}

/// [`HeldItems`] for code that holds a `&World`.
pub fn held_items(world: &World) -> &HeldItemCatalog {
    world.get_resource::<HeldItemCatalog>().unwrap_or(HeldItemCatalog::empty())
}

/// Ambition's shipped `held_items.ron`, for tests of the crates that read a
/// catalog: a fixture, not a default.
#[cfg(any(test, feature = "test-support"))]
pub fn test_held_items() -> &'static HeldItemCatalog {
    static CATALOG: LazyLock<HeldItemCatalog> = LazyLock::new(|| {
        let authored: AuthoredHeldItems =
            ron::from_str(include_str!("../../../game/ambition_content/assets/data/held_items.ron")).expect("the shipped held items parse");
        let mut catalog = HeldItemCatalog::default();
        catalog.state("ambition", HeldItemRows::lower(&authored).unwrap_or_else(|problems| panic!("{problems:?}"))).expect("one provider");
        catalog
    });
    &CATALOG
}

/// The item `id` names in [`test_held_items`]. Panics on an id that the
/// shipped file does not have.
#[cfg(any(test, feature = "test-support"))]
pub fn test_held_item(id: &str) -> HeldItemSpec {
    test_held_items().get(id).unwrap_or_else(|| panic!("the shipped file has no held item `{id}`")).clone()
}

#[cfg(test)]
mod tests;
