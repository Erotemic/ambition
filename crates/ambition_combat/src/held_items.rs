//! ECS-owned held item capability for actors.
//!
//! The item component is the durable answer to "what is this actor holding?".
//! Brain/action builders may derive an `ActionSet` from it, projectile visuals can
//! route by its id, and future item drops can read the same component without
//! adding archetype-specific Rust branches.

use bevy::prelude::{Commands, Component, Entity, Query};

/// Runtime component attached to actors that are visibly / mechanically holding
/// an item. The spec is data-authored in `character_archetypes.ron` and cloned onto
/// the actor when it spawns or changes state.
///
/// The [`HeldSource`] says what the hand's item IS, and so what letting go of
/// it means. A release never infers it from whether an object can be found.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct HeldItem {
    pub spec: ambition_characters::brain::HeldItemSpec,
    pub source: HeldSource,
}

/// What a hand's item is, and so what letting go of it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeldSource {
    /// A physical occurrence in this body's custody (`ItemCustody::Held`):
    /// picked up, drawn, caught or handed over. Letting go puts that same
    /// object down. Nothing is made.
    Occurrence,
    /// One of the participants' stored quantities (the bag), not yet an
    /// object: a menu or a script equipped it. Letting go spends one stored
    /// quantity and makes it an object, or is refused when none is left.
    Stored,
    /// The body's own equipment: its character's, or a scene's `actor.hold`.
    /// No store pays for it. Letting go makes it an object once, under the
    /// body's identity, and the hand is then empty.
    Own,
    /// A move's prop ([`MoveBrandishedItem`]): presentation and the move's
    /// verbs. It is never let go as an object and never owned.
    Prop,
}

impl HeldItem {
    /// A hand that holds a physical object in its custody.
    pub fn occurrence(spec: ambition_characters::brain::HeldItemSpec) -> Self {
        Self { spec, source: HeldSource::Occurrence }
    }

    /// A hand that holds one of the bag's stored quantities.
    pub fn stored(spec: ambition_characters::brain::HeldItemSpec) -> Self {
        Self { spec, source: HeldSource::Stored }
    }

    /// A hand that holds the body's own equipment.
    pub fn own(spec: ambition_characters::brain::HeldItemSpec) -> Self {
        Self { spec, source: HeldSource::Own }
    }

    /// A hand that holds a move's prop.
    pub fn prop(spec: ambition_characters::brain::HeldItemSpec) -> Self {
        Self { spec, source: HeldSource::Prop }
    }

    pub fn id(&self) -> &str {
        self.spec.id.as_str()
    }
}

impl HeldSource {
    /// The hand's item is one of the bag's quantities, not one more thing.
    pub fn is_stored(self) -> bool {
        self == Self::Stored
    }
}

/// What a MOVE put in this body's hand, and what it displaced.
///
/// ⭐ THE MEMORY IS THE WHOLE POINT. A brandish that simply removed the item
/// afterwards would disarm a fighter who was already carrying one — the pirate
/// raider holds a gun-sword, the heavy holds the heavy one — so the restore has
/// to be "put back exactly what was there", not "take the new one away".
///
/// ⛔ ROLLBACK STATE, and registered as such. It is derived from `MovePlayback`
/// on the tick the move starts and OUTLIVES that tick, which is the definition
/// of state a rewind has to carry: a body rolled back to before the draw must
/// not be holding the sword, and one rolled back to mid-move must be.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct MoveBrandishedItem {
    /// The move that drew it. The brandish ends when this move stops playing —
    /// asking the id rather than "is anything playing" so a move CANCELLED into
    /// another one that brandishes nothing still puts the old item back.
    pub move_id: String,
    /// The complete item spec displaced by the move, or `None` if the
    /// hand was empty. Store the value to restore it without a second
    /// catalog lookup that might fail and lose an existing item.
    pub previous: Option<HeldItem>,
}

/// The localizer's window on a brandish: WHICH move drew it and WHAT it
/// displaced.
///
/// ⛔ A PRESENCE PROBE SEES NOTHING OF THE VALUE, and `rollback_exit_oracle`
/// says so by name. Both fields are strings that decide what ends up in a
/// fighter's hand when the move stops, so a rewind that restored the component
/// with the wrong `previous` would be invisible without this.
pub fn move_brandished_item_probe(item: &MoveBrandishedItem) -> u64 {
    fn hash(text: &str) -> u64 {
        // FNV-1a: stable across builds and platforms, which `DefaultHasher` is
        // explicitly not.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in text.as_bytes() {
            h ^= u64::from(*byte);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }
    let mut out = hash(&item.move_id);
    // ⚠ Still the ID and nothing else: the probe's job is a stable checksum, and
    // widening it to the whole spec would change every recorded value for no
    // gain -- two bodies holding the same id hold the same spec.
    out = out.rotate_left(17) ^ item.previous.as_ref().map_or(0, |held| hash(&held.spec.id));
    out
}

/// Put a move's authored weapon in its owner's hand while it plays, and put
/// back what it displaced when it stops.
///
/// ⭐ THE MOVE IS THE AUTHORITY AND ITS CLOCK IS THE TIMER. There is no equip
/// duration to keep in step with the animation, because the brandish IS the
/// move playing — a move that gets a longer windup brandishes for longer by
/// construction, and a move interrupted at frame three puts the sword away at
/// frame three.
///
/// ⛔ IT NEVER TOUCHES A BODY WHOSE ITEM IT DID NOT PUT THERE. The guard is
/// [`MoveBrandishedItem`] rather than "does the held item match what the
/// character authors": a fighter who picked something up off the stage differs
/// from its authored row too, and a rule that could not tell those apart would
/// confiscate the pickup on the next tick.
pub fn brandish_the_playing_move_s_weapon(
    mut commands: Commands,
    // Only a body with a playing move or a brandished item can change (the
    // `(None, None)` arm does nothing): with no filter the query visited every
    // entity of the world each tick.
    bodies: Query<
        (
            Entity,
            Option<&crate::moveset::MovePlayback>,
            Option<&HeldItem>,
            Option<&MoveBrandishedItem>,
        ),
        bevy::ecs::query::Or<(
            bevy::ecs::query::With<crate::moveset::MovePlayback>,
            bevy::ecs::query::With<MoveBrandishedItem>,
        )>,
    >,
    // The swap changes the hand, so it re-derives the repertoire from the hand it
    // leaves behind — a put-back removal is invisible to any `Changed` filter.
    mut repertoires: Query<crate::hand::RepertoireQuery>,
) {
    let mut refold = |entity: Entity, held: Option<&HeldItem>| {
        if let Ok(mut repertoire) = repertoires.get_mut(entity) {
            repertoire.refold_with_held(held);
        }
    };
    for (entity, playback, held, brandished) in &bodies {
        let wants = playback.and_then(|pb| {
            pb.spec
                .equips
                .as_deref()
                .map(|item| (pb.spec.id.as_str(), item))
        });
        match (wants, brandished) {
            // Already brandishing this move's weapon — nothing to do.
            (Some((move_id, _)), Some(active)) if active.move_id == move_id => {}
            // A move that brandishes has started, or a different one took over.
            (Some((move_id, item)), _) => {
                // ⚠ THE NARROW REGISTRY IS THE RIGHT ONE HERE, unlike the
                // restore below. This resolves what the MOVE authored, and
                // `MoveSpec.equips` is authored in `ambition_characters`, which
                // cannot see `ambition_items` -- so the set a move can name IS
                // this table, by construction. A move cannot brandish `axe` or
                // `javelin`, and that is a coherent limit rather than the bug the
                // restore had: the failure is a WARNING about a name, not the
                // silent loss of an object the body owned.
                let Some(spec) = ambition_characters::brain::held_item_by_id(item) else {
                    // A warning and not a refusal: the move is fine without the
                    // prop, and a silent nothing is how a typo in an id becomes
                    // invisible.
                    bevy::log::warn!(
                        "move `{move_id}` brandishes `{item}`, which is not a registered held item"
                    );
                    continue;
                };
                // A prop: the move's, not the body's. It is never let go as
                // an object, and the restore puts back the hand it displaced.
                let brandishing = HeldItem::prop(spec);
                refold(entity, Some(&brandishing));
                commands.entity(entity).insert((
                    brandishing,
                    MoveBrandishedItem {
                        move_id: move_id.to_string(),
                        // ⛔ WHAT WAS THERE BEFORE THIS MOVE, which is not
                        // necessarily what the character authors: a body already
                        // brandishing another move's weapon remembers the item
                        // THAT one displaced, so a cancel chain unwinds to the
                        // fighter's own hands rather than to the middle of it.
                        previous: match brandished {
                            Some(active) => active.previous.clone(),
                            None => held.cloned(),
                        },
                    },
                ));
            }
            // The move ended. Put back exactly what it displaced.
            (None, Some(active)) => {
                let mut body = commands.entity(entity);
                body.remove::<MoveBrandishedItem>();
                // ⭐ NO LOOKUP. `previous` IS the spec, so `None` here means the
                // body was carrying nothing before the move -- the one reading
                // that legitimately ends with an empty hand.
                match active.previous.clone() {
                    Some(restored) => {
                        refold(entity, Some(&restored));
                        body.insert(restored);
                    }
                    None => {
                        refold(entity, None);
                        body.remove::<HeldItem>();
                    }
                }
            }
            (None, None) => {}
        }
    }
}

/// A SHOT BOUND TO A BRANDISH THAT IS GONE IS INTERRUPTED, NOT FIRED (ACT1).
///
/// A move that draws its own weapon admits its shot from that weapon
/// (`MovePlayback::ranged_source`), and the brandish is the move playing. When
/// something takes the drawn weapon out of the hand mid-move (knocked away,
/// dropped, taken), the admitted source has lost the thing that fires it, and
/// the use ends through the one teardown, before the advance can emit its
/// shot. The brandish then puts back what it displaced, as for any move that
/// ends. A move whose shot already left, or one that never drew (its draw not
/// yet applied), is left alone; a weapon swapped in some other way is the
/// admission-basis rule's, not this one's.
pub fn interrupt_shots_whose_brandish_is_gone(
    mut commands: Commands,
    mut bodies: Query<(Entity, &mut crate::moveset::MovePlayback, &MoveBrandishedItem, Option<&HeldItem>)>,
) {
    for (entity, mut playback, brandished, held) in &mut bodies {
        let Some(item) = playback.spec.equips.as_deref() else {
            continue;
        };
        if brandished.move_id != playback.spec.id || playback.ranged_source.is_none() {
            continue;
        }
        if held.is_some_and(|held| held.id() == item) {
            continue;
        }
        let t = playback.t;
        let shot_to_come = playback
            .spec
            .events
            .iter()
            .any(|ev| matches!(ev.kind, ambition_entity_catalog::MoveEventKind::Ranged) && ev.at_s > t);
        if shot_to_come {
            crate::moveset::cancel_move_playback(&mut commands, entity, &mut playback, crate::moveset::MoveEnd::Interrupted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_entity_catalog::{ClipBinding, MoveGates, MoveSpec};
    use bevy::ecs::system::RunSystemOnce as _;
    use bevy::prelude::*;

    /// End the move the way the engine does.
    ///
    /// ⛔ THROUGH `cancel_move_playback`, NOT BY STRIPPING THE COMPONENT. The
    /// absence contract `ending-a-move-goes-through-the-one-teardown-path`
    /// caught the first version of these tests doing the latter, and it is right
    /// to: a playback removed on its own orphans the move's live strike boxes,
    /// and a test that ends a move by a route the game never takes is measuring
    /// a different situation from the one it names.
    fn end_the_move(app: &mut App, body: Entity) {
        let mut playback = app
            .world()
            .entity(body)
            .get::<crate::moveset::MovePlayback>()
            .expect("the move is playing")
            .clone();
        app.world_mut()
            .run_system_once(move |mut commands: Commands| {
                crate::moveset::cancel_move_playback(&mut commands, body, &mut playback, crate::moveset::MoveEnd::Interrupted);
            })
            .expect("the teardown runs");
    }

    /// A move that draws `item`, or nothing.
    fn drawing(id: &str, item: Option<&str>) -> MoveSpec {
        MoveSpec {
            id: id.to_string(),
            display_name: None,
            clip: ClipBinding {
                clip: "special".to_string(),
                fallbacks: Vec::new(),
            },
            duration_s: 0.5,
            windows: Vec::new(),
            events: Vec::new(),
            gates: MoveGates::default(),
            start_impulse: None,
            charge_mult: 1.0,
            move_charge: None,
            charge_gesture: Default::default(),
            repeat: None,
            landing_lag_s: None,
            autocancel_after_s: None,
            sprite_spin_hz: None,
            equips: item.map(str::to_string),
            shot_damage: None,
            flow: None,
            source_motion: None,
        }
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_systems(Update, brandish_the_playing_move_s_weapon);
        app
    }

    fn held(app: &App, body: Entity) -> Option<String> {
        app.world()
            .entity(body)
            .get::<HeldItem>()
            .map(|item| item.id().to_string())
    }

    /// ⛔⛔ A WEAPON THIS REGISTRY HAS NEVER HEARD OF STILL COMES BACK.
    ///
    /// The restore used to resolve `previous` through
    /// `ambition_characters::brain::held_item_by_id` and remove the body's
    /// `HeldItem` when that returned `None`. Per item-custody I1 the hand is the
    /// record, so a weapon lost there was not in the bag either.
    ///
    /// ⭐ This test uses an id NO registry answers to, deliberately, and that
    /// choice is what let it outlive its own occasion. The defect was found while
    /// `axe` and `javelin` were rows in a SECOND table upstream of this crate;
    /// pinning the test on `axe` would have gone green in 2026-09-05's merge of
    /// the two registries while the shape it guards -- a restore that consults a
    /// registry at all -- survived untouched. The property is "the restore
    /// consults nothing", and an unresolvable id is the only way to state it.
    #[test]
    fn a_carried_weapon_no_registry_knows_is_returned_and_not_destroyed() {
        let mut app = app();
        let carried = ambition_characters::brain::HeldItemSpec {
            id: "a_weapon_no_registry_has_heard_of".to_string(),
            melee: None,
            ranged: None,
            use_behavior: Default::default(),
            rebinds: Default::default(),
        };
        assert!(
            ambition_characters::brain::held_item_by_id(&carried.id).is_none(),
            "premise: the id must be unresolvable, or this proves nothing"
        );

        let body = app
            .world_mut()
            .spawn((
                HeldItem::own(carried.clone()),
                crate::moveset::MovePlayback::new(
                    drawing("run_out_the_guns", Some("admiral_gun_sword")),
                    1.0,
                ),
            ))
            .id();

        app.update();
        assert_eq!(
            held(&app, body).as_deref(),
            Some("admiral_gun_sword"),
            "premise: the move must actually draw, or the restore never runs"
        );

        end_the_move(&mut app, body);
        app.update();
        assert_eq!(
            held(&app, body).as_deref(),
            Some(carried.id.as_str()),
            "the body was carrying a weapon this registry cannot resolve; the \
             brandish must hand back what it displaced, not destroy it"
        );
    }

    /// ⭐ ACT1: a move that drew its own gun and lost it before the shot ends
    /// there, and the shot never leaves; the same move still holding the gun
    /// plays on. The hand then gets back what the draw displaced.
    #[test]
    fn a_shot_whose_drawn_weapon_is_gone_is_interrupted() {
        for lost in [false, true] {
            let mut app = App::new();
            app.add_systems(Update, (interrupt_shots_whose_brandish_is_gone, brandish_the_playing_move_s_weapon).chain());
            let mut spec = drawing("run_out_the_guns", Some("admiral_gun_sword"));
            spec.events.push(ambition_entity_catalog::MoveEvent {
                at_s: 0.3,
                kind: ambition_entity_catalog::MoveEventKind::Ranged,
            });
            let mut playback = crate::moveset::MovePlayback::new(spec, 1.0);
            playback.ranged_source = Some(ambition_characters::brain::action_set::RangedActionSpec::bolt(240.0, 3));
            let body = app.world_mut().spawn(playback).id();
            app.update();
            assert_eq!(held(&app, body).as_deref(), Some("admiral_gun_sword"), "premise: the move drew its gun");
            if lost {
                app.world_mut().entity_mut(body).remove::<HeldItem>();
            }
            app.update();
            assert_eq!(
                app.world().get::<crate::moveset::MovePlayback>(body).is_none(),
                lost,
                "lost {lost}: the use ends exactly when its drawn weapon is gone"
            );
        }
    }

    #[test]
    fn a_move_that_draws_a_weapon_puts_it_in_an_empty_hand_and_takes_it_back() {
        let mut app = app();
        let body = app
            .world_mut()
            .spawn(crate::moveset::MovePlayback::new(
                drawing("run_out_the_guns", Some("admiral_gun_sword")),
                1.0,
            ))
            .id();
        app.update();
        assert_eq!(held(&app, body).as_deref(), Some("admiral_gun_sword"));

        // The move ends. The hand goes back to empty, and the brandish's own
        // memory goes with it.
        end_the_move(&mut app, body);
        app.update();
        assert_eq!(held(&app, body), None, "the gun-sword must be put away");
        assert!(app
            .world()
            .entity(body)
            .get::<MoveBrandishedItem>()
            .is_none());
    }

    /// ⛔⛔ THE ARM THAT MAKES THE MEMORY LOAD-BEARING. A brandish that simply
    /// removed the item afterwards passes the test above and DISARMS a fighter
    /// who was already carrying one — the pirate raider holds a gun-sword all
    /// match, and a side-special would confiscate it.
    #[test]
    fn a_body_that_was_already_armed_gets_its_own_weapon_back() {
        let mut app = app();
        let raiders_own = ambition_characters::brain::held_item_by_id("gun_sword")
            .expect("gun_sword is a registered held item");
        let body = app
            .world_mut()
            .spawn((
                HeldItem::own(raiders_own),
                crate::moveset::MovePlayback::new(
                    drawing("run_out_the_guns", Some("admiral_gun_sword")),
                    1.0,
                ),
            ))
            .id();
        app.update();
        assert_eq!(held(&app, body).as_deref(), Some("admiral_gun_sword"));

        end_the_move(&mut app, body);
        app.update();
        assert_eq!(
            held(&app, body).as_deref(),
            Some("gun_sword"),
            "the body's OWN weapon must come back, not nothing"
        );
    }

    /// ⛔ A CANCEL CHAIN UNWINDS TO THE FIGHTER'S OWN HANDS, not to the middle
    /// of itself: a second drawing move that took over must still remember what
    /// the FIRST one displaced.
    #[test]
    fn a_second_drawing_move_still_remembers_the_body_s_own_weapon() {
        let mut app = app();
        let raiders_own = ambition_characters::brain::held_item_by_id("gun_sword")
            .expect("gun_sword is a registered held item");
        let body = app
            .world_mut()
            .spawn((
                HeldItem::own(raiders_own),
                crate::moveset::MovePlayback::new(
                    drawing("first", Some("admiral_gun_sword")),
                    1.0,
                ),
            ))
            .id();
        app.update();
        app.world_mut().entity_mut(body).insert(
            crate::moveset::MovePlayback::new(drawing("second", Some("gun_sword_heavy")), 1.0),
        );
        app.update();
        assert_eq!(held(&app, body).as_deref(), Some("gun_sword_heavy"));

        end_the_move(&mut app, body);
        app.update();
        assert_eq!(
            held(&app, body).as_deref(),
            Some("gun_sword"),
            "the chain must unwind to the fighter's own weapon, not to the \
             first move's"
        );
    }

    /// ⛔ IT NEVER TOUCHES A BODY WHOSE ITEM IT DID NOT PUT THERE. A pickup that
    /// happened to differ from the character's authored row must survive a move
    /// that brandishes nothing.
    #[test]
    fn a_move_that_draws_nothing_leaves_a_carried_item_alone() {
        let mut app = app();
        let picked_up = ambition_characters::brain::held_item_by_id("gun_sword")
            .expect("gun_sword is a registered held item");
        let body = app
            .world_mut()
            .spawn((
                HeldItem::occurrence(picked_up),
                crate::moveset::MovePlayback::new(drawing("plain_jab", None), 1.0),
            ))
            .id();
        app.update();
        assert_eq!(held(&app, body).as_deref(), Some("gun_sword"));
        assert!(app
            .world()
            .entity(body)
            .get::<MoveBrandishedItem>()
            .is_none());
    }
}
