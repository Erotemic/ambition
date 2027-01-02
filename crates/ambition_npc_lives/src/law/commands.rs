//! The body in the conversation pays its own fine.
use super::*;
use ambition_authored_logic::{
    AuthoredArg, AuthoredAsk, CommandContext, CommandDescriptor, CommandId, CommandOutcome,
    ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, PublishCommand,
    PublishCondition, RunAuthoredCommand, WhyNot,
};
use ambition_characters::actor::BodyWallet;
use ambition_platformer2d_session::rooms::TravelOutcomes;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveBodyId};

const LAW: ParamSpec = ParamSpec {
    name: "law",
    kind: ParamKind::Name,
    summary: "the name of the law",
};
const WHO: ParamSpec = ParamSpec {
    name: "who",
    kind: ParamKind::Individual,
    summary: "the body responsible",
};
const KIND: ParamSpec = ParamSpec {
    name: "kind",
    kind: ParamKind::Name,
    summary: "assault, resisting, escape or the name of an item",
};

fn case(args: &[AuthoredArg]) -> Option<Case> {
    Some((
        args.first()?.as_name()?.to_owned(),
        args.get(1)?.as_reference()?.clone(),
    ))
}

fn holds(world: &World, case: &Case, question: &str) -> bool {
    let (name, who) = case;
    let Some(law) = world.resource::<LawBook>().0.get(name) else {
        return false;
    };
    let ledger = world.resource::<LawLedger>();
    let amount = ledger.owed(name, who);
    if amount <= 0 {
        return false;
    }
    match question {
        "wanted" => amount >= law.arrest_at,
        "can_pay" => crate::property::purse(world, who) >= amount,
        "can_let_off" => !ledger.pardoned(&(name.clone(), who.as_str().into())),
        "in_cell" => ledger
            .pursuits
            .get(case)
            .is_some_and(|p| p.phase == Phase::InCell),
        _ => false,
    }
}

pub(super) fn direct(
    world: &mut World,
    room: LiveRoomInstance,
    verb: &str,
    args: Vec<AuthoredArg>,
) {
    world.write_message(
        RunAuthoredCommand::new(
            CommandId::new("actor", verb),
            args,
            AuthoredAsk::new("law", verb.to_owned()),
        )
        .in_room(Some(room)),
    );
}

pub(super) fn transfer(
    world: &mut World,
    who: &SimId,
    room: LiveRoomInstance,
    place: &str,
    zone: Option<String>,
) {
    world.resource_mut::<TravelOutcomes>().request(
        LiveBodyId::new(who.clone(), Some(room)),
        place.to_owned(),
        zone,
    );
}

pub(super) fn close(world: &mut World, case: &Case, at: RoomWrite, reason: &str) {
    let (name, who) = case;
    let mut ledger = world.resource_mut::<LawLedger>();
    let amount = ledger.owed(name, who);
    if amount <= 0 {
        return;
    }
    let key = (name.clone(), who.as_str().to_owned());
    ledger.rows.recent.push((
        at,
        BillRow {
            owner: key.0.clone(),
            source: key.1.clone(),
            tick: at.tick,
            worth: -amount,
            thing: reason.into(),
        },
        None,
    ));
    if let Some(guard) = ledger.pursuits.remove(case).and_then(|p| p.guard) {
        direct(
            world,
            at.room,
            "release",
            vec![AuthoredArg::Occupant(guard, at.room)],
        );
    }
}

fn apply(world: &mut World, args: &[AuthoredArg], verb: &str) -> CommandOutcome {
    let Some(case) = case(args) else {
        return CommandOutcome::refused("Give the law and the body.");
    };
    let (name, who) = &case;
    let Some(law) = world.resource::<LawBook>().0.get(name).cloned() else {
        return CommandOutcome::refused("Unknown law.");
    };
    let Some((body, room)) = world
        .query::<(Entity, &SimId, &InRoomInstance)>()
        .iter(world)
        .find(|(_, id, at)| *id == who && args[1].occupant_room().is_none_or(|r| r == at.0))
        .map(|(e, _, at)| (e, at.0))
    else {
        return CommandOutcome::refused("The body is absent.");
    };
    let tick = world.resource::<SimTick>().0;
    let at = RoomWrite { room, tick };
    let amount = world.resource::<LawLedger>().owed(name, who);
    if verb == "report" {
        let kind = args[2].as_name().unwrap_or_default();
        let minute = crate::law::report_minute(world.resource(), world.get_resource());
        return world.resource_scope(|world, mut ledger: Mut<LawLedger>| {
            match ledger.report(at, case, &law, kind, world.get_resource(), minute) {
                Ok(()) => CommandOutcome::Done,
                Err(why) => CommandOutcome::refused(why),
            }
        });
    }
    if amount <= 0 {
        return CommandOutcome::refused("No fine is due.");
    }
    let in_cell = holds(world, &case, "in_cell");
    match verb {
        "pay" => {
            let Some(mut wallet) = world
                .get_mut::<BodyWallet>(body)
                .filter(|w| w.balance >= amount)
            else {
                return CommandOutcome::refused("Not enough coins.");
            };
            wallet.balance -= amount;
        }
        "let_off" if holds(world, &case, "can_let_off") => {}
        "serve" if in_cell => {
            world
                .resource_mut::<LawLedger>()
                .sentences
                .insert(who.clone(), at);
            if world
                .query_filtered::<Entity, With<DrivingParticipant>>()
                .iter(world)
                .count()
                == 1
            {
                let hours = ((amount + 9) / 10).min(6);
                world.write_message(
                    RunAuthoredCommand::new(
                        CommandId::new("world", "wait"),
                        vec![AuthoredArg::Number(hours.into())],
                        AuthoredAsk::new("law", "serve"),
                    )
                    .in_room(Some(room)),
                );
            }
        }
        "jail" | "resist" if !in_cell => {
            let minute = crate::law::report_minute(world.resource(), world.get_resource());
            let mut ledger = world.resource_mut::<LawLedger>();
            let Some(p) = ledger.pursuits.get_mut(&case) else {
                return CommandOutcome::refused("No active pursuit.");
            };
            if matches!(p.phase, Phase::Resisting | Phase::Arrest) {
                return CommandOutcome::refused("The guard is already acting.");
            }
            p.since = tick;
            if verb == "resist" {
                p.phase = Phase::Resisting;
                p.room = Some(room);
                ledger.charge(
                    at,
                    case.clone(),
                    "resisting".into(),
                    law.resisting,
                    true,
                    minute,
                );
                super::resist(world, &law, room, body, who);
            } else {
                let Some(cell) = &law.cell else {
                    return CommandOutcome::refused("This law has no cell.");
                };
                p.phase = Phase::Arrest;
                if let Some(guard) = p.guard.take() {
                    direct(
                        world,
                        room,
                        "release",
                        vec![AuthoredArg::Occupant(guard, room)],
                    );
                }
                arrest(world, &case, body, at, &cell.room);
            }
            return CommandOutcome::Done;
        }
        _ => return CommandOutcome::refused("This choice is unavailable."),
    }
    close(world, &case, at, verb);
    if let Some(cell) = law.cell.filter(|_| in_cell) {
        transfer(world, who, room, &cell.out.0, Some(cell.out.1));
    }
    CommandOutcome::Done
}

pub(crate) fn publish(app: &mut App) {
    macro_rules! question {
        ($verb:literal,$summary:literal) => {
            app.publish_condition(
                ConditionDescriptor {
                    id: ConditionId::new("law", $verb),
                    summary: $summary,
                    params: &[LAW, WHO],
                },
                |world, args| {
                    let Some(case) = case(args) else {
                        return ConditionOutcome::unanswerable(
                            "Give the law and the body.".to_owned(),
                        );
                    };
                    ConditionOutcome::from_bool(holds(world, &case, $verb), || {
                        WhyNot::new(
                            concat!("law.", $verb).to_owned(),
                            case.0,
                            format!("No such choice for {}", case.1.as_str()),
                        )
                    })
                },
            );
        };
    }
    question!("wanted", "the fine has reached the arrest threshold");
    question!("can_pay", "the body has enough coins to pay its fine");
    question!(
        "can_let_off",
        "the body has an offence and has never received a pardon"
    );
    question!("in_cell", "the body is serving a sentence");
    macro_rules! command {
        ($verb:literal,$summary:literal,$params:expr) => {
            app.publish_command(
                CommandDescriptor {
                    id: CommandId::new("law", $verb),
                    summary: $summary,
                    params: $params,
                },
                |world: &mut World, args: &[AuthoredArg], _: &CommandContext| {
                    apply(world, args, $verb)
                },
            );
        };
    }
    command!(
        "pay",
        "take the fine from the body and release it",
        &[LAW, WHO]
    );
    command!("let_off", "pardon the body once for this law", &[LAW, WHO]);
    command!("report", "report a witnessed offence", &[LAW, WHO, KIND]);
    command!("jail", "take the offender to the cell", &[LAW, WHO]);
    command!(
        "serve",
        "serve the sentence and leave the cell",
        &[LAW, WHO]
    );
    command!(
        "resist",
        "fight the guards until one side yields",
        &[LAW, WHO]
    );
}

pub(super) fn arrest(world: &mut World, case: &Case, body: Entity, at: RoomWrite, cell: &str) {
    use ambition_platformer2d_actor::control::possession::{PossessionState, release_body};
    if world
        .get_resource::<PossessionState>()
        .is_some_and(PossessionState::any_possessed)
        && world
            .run_system_cached_with(release_body, body)
            .unwrap_or(false)
    {
        close(world, case, at, "released");
        let _ =
            world.run_system_cached_with(super::pursuit::speak, (body, at.room, "law.released"));
        return;
    }
    transfer(world, &case.1, at.room, cell, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn law() -> Law {
        Law {
            rooms: Default::default(), guards: Default::default(), goods: Default::default(),
            assault: 8, resisting: 4, escape: 6, arrest_at: 20, word_seconds: 30,
            forget_hours: 2, talk: String::new(), cell: None, until_boss: None, excused: vec![],
        }
    }

    #[test]
    fn a_room_rewind_restores_the_deadline_and_the_unused_pardon() {
        let mut world = World::new();
        let case = ("town".to_owned(), SimId::from_snapshot("slot:0".into()));
        let key = (case.0.clone(), case.1.as_str().to_owned());
        world.insert_resource(LawBook(BTreeMap::from([(case.0.clone(), law())])));
        world.init_resource::<LawLedger>();
        let at = |room, tick| RoomWrite { room: LiveRoomInstance::from_ordinal(room), tick };
        let report = |world: &mut World, at, minute| {
            world.resource_mut::<LawLedger>().report(at, case.clone(), &law(), "assault", None, minute).unwrap();
        };
        report(&mut world, at(1, 1), 10);
        world.resource_mut::<LawLedger>().settle(700);
        report(&mut world, at(2, 701), 25);
        report(&mut world, at(1, 702), 40);
        for reason in ["paid", "let_off"] {
            close(&mut world, &case, at(1, 703), reason);
            assert_eq!(world.resource::<LawLedger>().owed(&case.0, &case.1), 0);
            retract(&mut world, at(1, 703).room, 701);
            let ledger = world.resource::<LawLedger>();
            assert_eq!(ledger.owed(&case.0, &case.1), 16);
            assert_eq!(ledger.last_minute(&key), Some(25));
            assert!(holds(&world, &case, "can_let_off"));
        }
        retract(&mut world, at(2, 701).room, 700);
        assert_eq!(world.resource::<LawLedger>().last_minute(&key), Some(10));
    }

    #[test]
    fn equal_reports_survive_a_save_and_settlement() {
        let mut world = World::new();
        let case = ("town".to_owned(), SimId::from_snapshot("slot:0".into()));
        let at = RoomWrite { room: LiveRoomInstance::from_ordinal(1), tick: 10 };
        let mut ledger = LawLedger::default();
        for _ in 0..2 {
            ledger.report(at, case.clone(), &law(), "assault", None, 20).unwrap();
        }
        assert_eq!(ledger.owed(&case.0, &case.1), 16);
        world.insert_resource(ledger);
        let saved = world.run_system_once_with(mirror, None).unwrap().unwrap();
        world.resource_mut::<LawLedger>().settle(1000);
        assert_eq!(world.resource::<LawLedger>().owed(&case.0, &case.1), 16);
        world.run_system_once_with(restore, SectionRead::Read(saved)).unwrap();
        assert_eq!(world.resource::<LawLedger>().owed(&case.0, &case.1), 16);
        close(&mut world, &case, at, "paid");
        let mut ledger = world.resource_mut::<LawLedger>();
        ledger.report(at, case.clone(), &law(), "assault", None, 30).unwrap();
        ledger.settle(1000);
        assert_eq!(ledger.owed(&case.0, &case.1), 8);
    }
}
