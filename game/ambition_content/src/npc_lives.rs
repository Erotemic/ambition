//! Ambition's NPC lives (`data/npc_lives.ron`), published to the engine's
//! executor as its [`LifeBook`]. A content reload publishes the book again,
//! so an edited domain is the next plan's domain.

use std::sync::Arc;

use ambition_content_schemas::npc_lives::{lowered_npc_lives, NpcLives, Observation as Authored};
use ambition_platformer2d::lives::expedition::{ClearFirst, Departure, Expedition, OpenRoad, RoadTask};
use ambition_content_schemas::npc_lives::Departure as AuthoredDeparture;
use ambition_platformer2d::lives::gathering::{Attendance, Cue, Gathering};
use ambition_platformer2d::lives::life::{LifeBook, LifePlanner, LifeSpec, Observation};
use ambition_platformer2d::lives::property::{PropertyBook, RoomProperty};
use ambition_platformer2d::lives::social::{Relationship, SocialBook};
use bevy::prelude::App;

/// The book of `lives`. Absent means no lives: no body plans.
pub fn life_book(lives: Option<&NpcLives>) -> LifeBook {
    let Some(lives) = lives else {
        return LifeBook::default();
    };
    let authored = lives;
    let lives = authored.expanded();
    LifeBook {
        stroll: None,
        domains: lives
            .domains
            .iter()
            .map(|(name, domain)| (name.clone(), Arc::new(domain.clone()) as Arc<dyn LifePlanner>))
            .collect(),
        lives: lives
            .lives
            .iter()
            .map(|(character, row)| {
                let observes = row
                    .observes
                    .iter()
                    .map(|(name, observation)| {
                        let observation = match observation {
                            Authored::Free(thing) => Observation::Free(thing.clone()),
                            Authored::Present(character) => Observation::Present(character.clone()),
                            Authored::InRoom(room) => Observation::InRoom(room.clone()),
                            Authored::AtPlace(anchor) => Observation::AtPlace(anchor.clone()),
                            Authored::Knows(fact) => Observation::Knows(fact.clone()),
                            Authored::WitnessedHarm(person) => Observation::WitnessedHarm(person.clone()),
                            Authored::Called(stage) => Observation::Called(stage.clone()),
                            Authored::Raining(climate) => Observation::Raining(climate.clone()),
                        };
                        (name.clone(), observation)
                    })
                    .collect();
                (character.clone(), LifeSpec {
                        domain: row.domain.clone(),
                        active_after_flag: row.active_after_flag.clone(),
                        away_between: row.away_between.clone(),
                        retrospective: !authored.schedules.contains_key(&authored.lives[character].domain),
                        reconstruct_presence: row.reconstruct_presence,
                        facts: row.facts.clone(),
                        authored: row.authored.clone(),
                        daily: row.daily.clone(),
                        lines: row.lines.clone(),
                        observes,
                        activity_rows: row.activity_rows.clone(),
                        activity_ends: row.activity_ends.clone(),
                        activity_calls: row.activity_calls.clone(),
                        wears: row.wears.clone(),
                    })
            })
            .collect(),
        dormant_brains: lives.lives.iter().filter_map(|(character, row)| {
            row.dormant_brain.as_ref().map(|brain| (character.clone(), brain.clone()))
        }).collect(),
        expeditions: lives.expeditions.iter().filter(|(id, _)| {
            crate::worlds::distribution().is_none_or(|d| d.spec.also.expeditions.contains(id))
        }).map(|(name, trip)| (name.clone(), Expedition {
            helps_blocked_to: trip.helps_blocked_to.clone(),
            departure: match trip.departure {
                AuthoredDeparture::EveryDays(n) => Departure::EveryDays(n),
                AuthoredDeparture::GuardRequest => Departure::GuardRequest,
            },
            hours: trip.hours, rendezvous: trip.rendezvous.clone(),
            outbound_via: trip.outbound_via.clone(),
            renews: trip.renews.clone(),
            open_road: trip.open_road.as_ref().map(|road| OpenRoad { when: road.when.clone(), stop: road.stop.clone() }),
            rally: trip.rally.clone(), brain: trip.brain.clone(), members: trip.members.clone(),
            leg_minutes: trip.leg_minutes.unwrap_or(120), site_minutes: trip.site_minutes.unwrap_or(8),
            prep_minutes: trip.prep_minutes.unwrap_or(0), prep_rows: trip.prep_rows.clone(),
            site_rows: trip.site_rows.clone(), clears_the_road: trip.clears_the_road,
            formation: trip.formation.clone(),
            needs_at_site: trip.needs_at_site.clone(),
            clears: trip.clears.as_ref().map(|fight| ClearFirst { until: fight.until.clone(), marks: fight.marks.clone() }),
            road_tasks: trip.road_tasks.iter().map(|task| RoadTask {
                at: task.at.clone(), until: task.until.clone(), run: task.run.clone(),
            }).collect(),
        })).collect(),
        gatherings: lives.gatherings.iter().map(|(name, row)| {
            use ambition_content_schemas::npc_lives::Attendance as Authored;
            let scenes = row.scenes.iter().map(|scene| scene.iter().map(|turn| {
                turn.iter().map(|cue| Cue {
                    speaker: cue.speaker.clone(), text: cue.text.clone(), pose: cue.pose.clone(), with: cue.with.clone(),
                    attendance: match cue.attendance {
                        Authored::Any => Attendance::Any,
                        Authored::Full => Attendance::Full,
                        Authored::Missing => Attendance::Missing,
                    },
                }).collect()
            }).collect()).collect();
            (name.clone(), Gathering {
                table: row.table.clone(), hours: row.hours, members: row.members.clone(), minimum: row.minimum,
                wait_seconds: row.wait_seconds, cue_seconds: row.cue_seconds, scenes,
            })
        }).collect(),
        offices: lives.offices.iter().map(|(name, office)| {
            use ambition_content_schemas::npc_lives::OfficeVoice as Authored;
            use ambition_platformer2d::lives::office::{Office, OfficeSeat, OfficeVoice};
            (name.clone(), Office {
                gear: office.gear.clone(), item: office.item.clone(), hours: office.hours.clone(), brain: office.brain.clone(),
                leg_minutes: office.leg_minutes.unwrap_or(120),
                seats: office.seats.iter().map(|seat| OfficeSeat {
                    character: seat.character.clone(), home: seat.home.clone(), guest: seat.guest.clone(),
                }).collect(),
                lines: office.lines.iter().map(|(voice, text)| (match voice {
                    Authored::Giver => OfficeVoice::Giver,
                    Authored::Taker => OfficeVoice::Taker,
                }, text.clone())).collect(),
            })
        }).collect(),
        holds: lives.holds.clone(),
        gestures: lives.gestures.iter().map(|(row, gesture)| (row.clone(), ambition_platformer2d::lives::life::Gesture {
            lasts: gesture.lasts, every: gesture.every, loops: gesture.loops, company: gesture.company,
        })).collect(),
        seats: lives.seats.clone(),
        calls: lives.calls.iter().map(|(id, call)| (id.clone(), (call.members.clone(), call.hours))).collect(),
        instruments: lives.instruments.iter().map(|(name, instrument)| {
            use ambition_content_schemas::npc_lives::Instrument as Authored;
            use ambition_platformer2d::lives::performance::Instrument;
            let instrument = match instrument {
                Authored::Seated { row, prop_row } => Instrument::Seated { row: row.clone(), prop_row: prop_row.clone() },
                Authored::Portable { item, row } => Instrument::Portable { item: item.clone(), row: row.clone() },
            };
            (name.clone(), instrument)
        }).collect(),
    }
}

pub(super) fn register(app: &mut App) {
    let pack = crate::pack::select(app.world_mut());
    publish(app.world_mut(), &pack);
    #[cfg(feature = "audio")]
    {
        use bevy::prelude::{IntoScheduleConfigs, Update};
        app.init_resource::<ambition_audio::music::LiveRoomMusic>();
        app.add_systems(Update, publish_performance_music
            .after(ambition_platformer2d::platformer::schedule::GameplaySimulationRoot)
            .before(ambition_audio::music::MusicGoalPublication));
    }
}

/// The reload half: the candidate pack's lives replace the book.
pub(crate) fn publish(world: &mut bevy::ecs::world::World, pack: &ambition_content_pack::PreparedContentPack) {
    let lives = lowered_npc_lives(pack);
    let mut book = life_book(lives);
    book.stroll = ambition_characters::actor::character_catalog::lowered_catalog(pack)
        .and_then(|catalog| catalog.locomotion_presets.get("stroll"))
        .map(|preset| preset.run_speed);
    world.insert_resource(book);
    world.insert_resource(social_book(lives));
    world.insert_resource(property_book(lives));
    world.insert_resource(law_book(lives));
    #[cfg(feature = "audio")]
    world.insert_resource(PerformanceScores(lives.map_or_else(Vec::new, |book| book.performance_scores.clone())));
}

fn property_book(lives: Option<&NpcLives>) -> PropertyBook {
    PropertyBook(lives.into_iter().flat_map(|lives| &lives.property).map(|(room, row)| (room.clone(), RoomProperty {
        owner: row.owner.clone(),
        worth: row.worth.clone(),
        limit: row.limit,
        excused: row.excused.clone(),
        patience: row.patience,
    })).collect())
}

fn social_book(lives: Option<&NpcLives>) -> SocialBook {
    use ambition_content_schemas::npc_lives::Relationship as Authored;

    let mut book = SocialBook::default();
    let Some(lives) = lives else { return book };
    for members in lives.friend_groups.values() {
        for person in members {
            let profile = book.0.entry(person.clone()).or_default();
            profile.relationships.extend(members.iter().filter(|other| *other != person)
                .map(|other| (other.clone(), Relationship::Friend)));
        }
    }
    for (person, row) in &lives.people {
        let profile = book.0.entry(person.clone()).or_default();
        profile.knows.clone_from(&row.knows);
        profile.relationships.extend(row.relationships.iter().map(|(other, kind)| {
            let relation = match kind {
                Authored::Friend => Relationship::Friend,
                Authored::Family => Relationship::Family,
                Authored::Colleague => Relationship::Colleague,
                Authored::Protects => Relationship::Protects,
                Authored::Rival => Relationship::Rival,
            };
            (other.clone(), relation)
        }));
    }
    book
}

#[cfg(feature = "audio")]
#[derive(bevy::prelude::Resource)]
struct PerformanceScores(Vec<ambition_content_schemas::npc_lives::PerformanceScore>);

/// The scene in which the bear breaks the dial of Hobford.
pub(crate) const BEAR_ON_THE_DIAL: &str = "intro_bear_on_the_dial";
/// The flag that the bear is in the air: the music of the room stops.
#[cfg(any(feature = "audio", all(test, feature = "render")))]
pub(crate) const BEAR_DROPS: &str = "intro_bear_drop";

#[cfg(feature = "audio")]
fn publish_performance_music(
    scores: bevy::prelude::Res<PerformanceScores>,
    catalogs: Option<bevy::prelude::Res<ambition_audio::music::AdaptiveMusicCatalogRegistry>>,
    fighters: bevy::prelude::Query<(bevy::prelude::Entity,
        &ambition_platformer2d::characters::actor::CharacterForm,
        &ambition_platformer2d::actors::body::direction::Fighting)>,
    mut music: bevy::prelude::ResMut<ambition_audio::music::LiveRoomMusic>,
    scenes: Option<bevy::prelude::Res<ambition_cutscene::ActiveCutscene>>,
    save: Option<bevy::prelude::Res<ambition_persistence::save::AmbitionGameSave>>,
    rooms: ambition_platformer2d::platformer::lifecycle::LiveRooms,
    playing: bevy::prelude::Query<(bevy::prelude::Entity, Option<&ambition_platformer2d::lives::seating::FurnitureUse>,
        Option<&ambition_platformer2d::lives::performance::PlayingItem>), bevy::prelude::Or<(
        bevy::prelude::With<ambition_platformer2d::lives::seating::FurnitureUse>,
        bevy::prelude::With<ambition_platformer2d::lives::performance::PlayingItem>,
    )>>,
) {
    use std::collections::{BTreeMap, BTreeSet};

    let mut slots: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for (body, seated, handheld) in &playing {
        let slot = seated.and_then(|seat| seat.performance().map(|(slot, _)| slot)).or_else(|| handheld.and_then(|held| held.playing_at()));
        if let Some((room, slot)) = rooms.of(body).zip(slot) {
            slots.entry(room.ordinal()).or_default().insert(slot);
        }
    }
    let mut audible: BTreeMap<_, _> = slots.into_iter().filter_map(|(room, slots)| {
        let score = scores.0.iter().find(|score| score.requires.iter().all(|slot| slots.contains(slot.as_str())))?;
        Some((room, (score.cue.clone(), score.state.clone())))
    }).collect();
    // A directed boss has one combat phase. Its order ends on retreat.
    if let Some(catalog) = catalogs.as_deref().and_then(|c| c.catalog_for(crate::AMBITION_CONTENT_PROVIDER)) {
        let mut bosses = Vec::new();
        for (body, form, fight) in &fighters {
            if fight.role != ambition_platformer2d::actors::body::direction::FightRole::RetreatingBoss {
                continue;
            }
            let Some(room) = rooms.of(body) else { continue };
            let Some(binding) = catalog.binding_for_boss(form.id()) else { continue };
            if let Some(phase) = binding.phase_states.iter().find(|phase| phase.phase == "Phase1") {
                bosses.push((room.ordinal(), (binding.cue_id.clone(), phase.state.clone())));
            }
        }
        bosses.sort();
        audible.extend(bosses);
    }
    // The ordinary score stops on the drop. The fight orders start the theme.
    let mut silence = BTreeSet::new();
    if save.is_some_and(|save| save.data().flag(BEAR_DROPS)) {
        for scene in scenes.iter().flat_map(|scenes| scenes.iter()) {
            if scene.script_id() == BEAR_ON_THE_DIAL {
                silence.extend(scene.room);
            }
        }
    }
    if music.silence != silence {
        music.silence = silence;
    }
    if music.cues != audible {
        music.cues = audible;
    }
}

fn law_book(lives: Option<&NpcLives>) -> ambition_platformer2d::lives::law::LawBook {
    use ambition_platformer2d::lives::law::{Law, LawBook};
    LawBook(lives.into_iter().flat_map(|lives| &lives.laws).map(|(name, row)| (name.clone(), Law {
        rooms: row.rooms.clone(),
        guards: row.guards.clone(),
        goods: row.goods.clone(),
        assault: row.assault,
        resisting: row.resisting,
        escape: row.escape,
        arrest_at: row.arrest_at,
        word_seconds: row.word_seconds,
        forget_hours: row.forget_hours,
        talk: row.talk.clone(),
        cell: row.cell.as_ref().map(|cell| ambition_platformer2d::lives::law::Cell {
            room: cell.room.clone(),
            out: cell.out.clone(),
            desk: cell.desk.clone(),
        }),
        until_boss: row.until_boss.clone(),
        excused: row.excused.clone(),
    })).collect())
}
