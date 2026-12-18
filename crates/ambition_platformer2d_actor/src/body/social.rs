//! Authored relationships and the harm a resident witnessed.

use std::collections::{BTreeMap, BTreeSet};

use ambition_characters::{
    actor::{BodyHealth, CharacterForm},
    perception::Viewport,
};
use ambition_damage::{BodyHitResolution, BodyHitResolved};
use ambition_persistence::save_data::{DurableSection, SectionRead};
use ambition_platformer2d_core::{replay_messages::ReplayMessageReader, BodyKinematics};
use ambition_platformer2d_shared_tangle::{
    authored_logic::{
        AuthoredArg, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec,
        PublishCondition, WhyNot,
    },
    lifecycle::{LiveRoomInstance, LiveRooms, RoomWrite},
    sim_id::SimId,
};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_time::SimTick;
use bevy::prelude::*;

use super::{life::LifeLedger, perception::SenseExtent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relationship {
    Friend,
    Family,
    Colleague,
    Protects,
    Rival,
}

#[derive(Clone, Debug, Default)]
pub struct ResidentProfile {
    pub knows: BTreeSet<String>,
    pub relationships: BTreeMap<String, Relationship>,
}

#[derive(Resource, Default)]
pub struct SocialBook(pub BTreeMap<String, ResidentProfile>);

impl SocialBook {
    fn helps(&self, resident: &str, victim: &str) -> bool {
        self.0
            .get(resident)
            .and_then(|profile| profile.relationships.get(victim))
            .is_some_and(|kind| {
                matches!(
                    kind,
                    Relationship::Friend | Relationship::Family | Relationship::Protects
                )
            })
    }

    pub(crate) fn knows(&self, resident: &str, fact: &str) -> bool {
        self.0
            .get(resident)
            .is_some_and(|profile| profile.knows.contains(fact))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct HarmFact {
    pub observer: String,
    pub victim: String,
    /// The occurrence the resident identified as the source.
    pub source: String,
    pub fatal: bool,
}

ambition_persistence::canonical_encoding!(HarmFact {
    observer,
    victim,
    source,
    fatal
});

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WitnessMemory {
    settled: BTreeSet<HarmFact>,
    recent: Vec<(RoomWrite, SeenAttack)>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum SeenAttack {
    Harm(HarmFact),
    Strike { observer: String, source: String },
}

impl SeenAttack {
    fn harm(&self) -> Option<&HarmFact> {
        match self {
            Self::Harm(fact) => Some(fact),
            Self::Strike { .. } => None,
        }
    }

    fn participants(&self) -> (&str, &str) {
        match self {
            Self::Harm(fact) => (&fact.observer, &fact.source),
            Self::Strike { observer, source } => (observer, source),
        }
    }
}

impl WitnessMemory {
    fn facts(&self) -> impl Iterator<Item = &HarmFact> {
        self.settled
            .iter()
            .chain(self.recent.iter().filter_map(|(_, attack)| attack.harm()))
    }

    pub(crate) fn sources<'a>(
        &'a self,
        observer: &'a str,
        room: LiveRoomInstance,
        now: u64,
    ) -> impl Iterator<Item = &'a str> {
        self.recent.iter().filter_map(move |(written, attack)| {
            let (witness, source) = attack.participants();
            (written.room == room && now.saturating_sub(written.tick) < 180 && witness == observer)
                .then_some(source)
        })
    }

    pub(crate) fn active_rooms(
        &self,
        now: u64,
    ) -> impl Iterator<Item = LiveRoomInstance> + Clone + '_ {
        self.recent.iter().filter_map(move |(written, _)| {
            (now.saturating_sub(written.tick) < 180).then_some(written.room)
        })
    }

    pub(crate) fn witnessed(&self, observer: &str, victim: &str, fatal: bool) -> bool {
        self.facts().any(|fact| {
            fact.observer == observer && fact.victim == victim && (!fatal || fact.fatal)
        })
    }

    fn distrusts(&self, observer: &str, source: &str) -> bool {
        self.facts()
            .any(|fact| fact.observer == observer && fact.source == source)
    }

    fn settle(&mut self, now: u64) {
        if self
            .recent
            .iter()
            .any(|(write, _)| write.beyond_the_horizon(now))
        {
            self.recent.retain(|(write, attack)| {
                if write.beyond_the_horizon(now) {
                    if let Some(fact) = attack.harm() {
                        self.settled.insert(fact.clone());
                    }
                    false
                } else {
                    true
                }
            });
        }
    }
}

pub(crate) fn observe_harm(
    book: Option<Res<SocialBook>>,
    ledger: Option<ResMut<LifeLedger>>,
    mut hits: ReplayMessageReader<BodyHitResolved>,
    tick: Option<Res<SimTick>>,
    senses: SenseExtent,
    rooms: LiveRooms,
    specs: Option<LiveRoomSpecs>,
    bodies: Query<(Entity, &CharacterForm, &SimId, &BodyKinematics, &BodyHealth)>,
) {
    let (Some(book), Some(mut ledger), Some(tick), Some(specs)) = (book, ledger, tick, specs)
    else {
        hits.read().for_each(drop);
        return;
    };
    if ledger
        .witnesses
        .recent
        .iter()
        .any(|(write, _)| write.beyond_the_horizon(tick.0))
    {
        ledger.witnesses.settle(tick.0);
    }
    let extent = senses.resolve();
    for hit in hits.read() {
        let Some(extent) = extent.filter(|_| hit.observed_at == tick.0 && !book.0.is_empty())
        else {
            continue;
        };
        let injury = match hit.resolution {
            BodyHitResolution::Damaged { damage, died } if damage > 0 => Some(died),
            BodyHitResolution::Protected
            | BodyHitResolution::Blocked
            | BodyHitResolution::Armored
            | BodyHitResolution::WalletShielded { .. }
                if hit.raw_damage > 0 =>
            {
                None
            }
            _ => continue,
        };
        let (Some(room), Some(source)) = (hit.identity.room, hit.attacker) else {
            continue;
        };
        if source == hit.body
            || rooms.of(source) != Some(room)
            || rooms.of(hit.body) != Some(room)
            || !specs
                .definition_in(room)
                .is_some_and(|room| !room.spec().metadata.gallery)
        {
            continue;
        }
        let (Ok((_, _, source_id, attacker, _)), Ok((_, victim, _, injured, _))) =
            (bodies.get(source), bodies.get(hit.body))
        else {
            continue;
        };
        let written = RoomWrite { room, tick: tick.0 };
        let mut seen = BTreeSet::new();
        for (entity, observer, _, body, health) in &bodies {
            if entity == source
                || entity == hit.body
                || !health.alive()
                || !book.helps(observer.id(), victim.id())
                || rooms.of(entity) != Some(room)
            {
                continue;
            }
            let view = Viewport::around(body.pos, extent);
            if view.contains(attacker.pos) && view.contains(injured.pos) {
                let observer = observer.id().into();
                let source = source_id.as_str().into();
                let attack = match injury {
                    Some(fatal) => SeenAttack::Harm(HarmFact {
                        observer,
                        victim: victim.id().into(),
                        source,
                        fatal,
                    }),
                    None => SeenAttack::Strike { observer, source },
                };
                seen.insert(attack);
            }
        }
        for fact in seen {
            if !ledger.witnesses.recent.contains(&(written, fact.clone())) {
                ledger.witnesses.recent.push((written, fact));
            }
        }
    }
}

pub(crate) fn retract_room_witnesses(world: &mut World, room: LiveRoomInstance, saved_at: u64) {
    if let Some(mut ledger) = world.get_resource_mut::<LifeLedger>() {
        ledger
            .witnesses
            .recent
            .retain(|(written, _)| !written.retracted_by(room, saved_at));
    }
}

pub(crate) struct SocialMemorySection;

impl DurableSection for SocialMemorySection {
    const KEY: &'static str = "actor.witnessed_harm";
    type Value = BTreeSet<HarmFact>;
}

pub(crate) fn mirror(
    In(saved): In<Option<BTreeSet<HarmFact>>>,
    ledger: Res<LifeLedger>,
) -> Option<BTreeSet<HarmFact>> {
    if !ledger.is_changed() || (saved.is_none() && ledger.witnesses.facts().next().is_none()) {
        return None;
    }
    let facts = ledger.witnesses.facts().cloned().collect();
    (saved.as_ref() != Some(&facts)).then_some(facts)
}

pub(crate) fn restore(
    In(saved): In<SectionRead<BTreeSet<HarmFact>>>,
    mut ledger: ResMut<LifeLedger>,
) {
    let settled = match saved {
        SectionRead::Read(facts) => facts,
        _ => BTreeSet::new(),
    };
    ledger.witnesses = WitnessMemory {
        settled,
        recent: Vec::new(),
    };
}

pub(crate) fn publish_conditions(app: &mut App) {
    const RESIDENT: ParamSpec = ParamSpec {
        name: "resident",
        kind: ParamKind::Name,
        summary: "the named resident",
    };
    const SUBJECT: ParamSpec = ParamSpec {
        name: "subject",
        kind: ParamKind::Name,
        summary: "the fact or resident id",
    };
    const SOURCE: ParamSpec = ParamSpec {
        name: "source",
        kind: ParamKind::Individual,
        summary: "the body that caused the harm",
    };
    let questions: [(
        &str,
        &[ParamSpec],
        fn(&World, &[AuthoredArg]) -> ConditionOutcome,
    ); 4] = [
        ("knows", &[RESIDENT, SUBJECT], |world, args| {
            answer(world, args, "knows")
        }),
        ("witnessed_harm", &[RESIDENT, SUBJECT], |world, args| {
            answer(world, args, "witnessed_harm")
        }),
        ("witnessed_death", &[RESIDENT, SUBJECT], |world, args| {
            answer(world, args, "witnessed_death")
        }),
        ("distrusts", &[RESIDENT, SOURCE], |world, args| {
            answer(world, args, "distrusts")
        }),
    ];
    for (name, params, ask) in questions {
        app.publish_condition(
            ConditionDescriptor {
                id: ConditionId::new("resident", name),
                summary: "read the resident's authored knowledge or witnessed harm",
                params,
            },
            ask,
        );
    }
}

fn answer(world: &World, args: &[AuthoredArg], name: &str) -> ConditionOutcome {
    let [resident, subject] = args else {
        return ConditionOutcome::unanswerable("expected a resident and a subject");
    };
    let subject = subject
        .as_name()
        .or_else(|| subject.as_reference().map(SimId::as_str));
    let Some((resident, subject)) = resident.as_name().zip(subject) else {
        return ConditionOutcome::unanswerable("expected a resident and a subject");
    };
    let Some(book) = world
        .get_resource::<SocialBook>()
        .filter(|book| book.0.contains_key(resident))
    else {
        return ConditionOutcome::unanswerable(format!(
            "there is no social profile for {resident}"
        ));
    };
    let Some(ledger) = world.get_resource::<LifeLedger>() else {
        return ConditionOutcome::unanswerable("this session has no resident memory");
    };
    let answer = match name {
        "knows" => book.knows(resident, subject),
        "witnessed_harm" => ledger.witnesses.witnessed(resident, subject, false),
        "witnessed_death" => ledger.witnesses.witnessed(resident, subject, true),
        _ => ledger.witnesses.distrusts(resident, subject),
    };
    ConditionOutcome::from_bool(answer, || {
        WhyNot::new("resident", resident, format!("no {name} for {subject}"))
    })
}
