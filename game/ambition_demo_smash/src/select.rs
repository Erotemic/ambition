//! Pure character-select state for up to four match seats.
//!
//! Each slot independently records its occupant (absent/controller/CPU) and selected
//! character. A match may start only when at least two slots participate and every
//! participating slot has selected a character. Input sources may claim a slot by
//! selecting a fighter or by explicitly changing a slot role; rendering/input handling
//! lives in `select_screen`.

#[cfg(test)]
use crate::starting_stocks;
use crate::{MatchParticipant, MatchParticipantRoster};

/// One screen, four slots: the same ceiling as the versus stage and
/// `SlotControls`.
pub const MAX_SMASH_SEATS: usize = 4;

/// How many local input sources the select screen gives a hand: the keyboard
/// and one pad for each slot. Four pads can then fill the four slots with the
/// keyboard in none of them, and the keyboard can take a slot when a pad
/// leaves one free. A hand is not a slot: see
/// [`SmashSelect::slot_driven_by`].
pub const MAX_SELECT_SOURCES: usize = MAX_SMASH_SEATS + 1;

/// The fighter ids the select grid asks for, in grid order: `roster` in the
/// pack's `data/smash_rules.ron`. [`SmashRoster::assemble`] drops the ids the
/// composition does not have, in order.
pub fn smash_roster(packs: &ambition_platformer2d::content::SelectedPacks) -> ambition_platformer2d::content::PackRow<[String]> {
    smash_roster_of(packs.of(&crate::smash_pack::PACK))
}

/// [`smash_roster`] in `generation`: what a caller with no system boundary reads.
pub fn smash_roster_of(generation: ambition_platformer2d::content::PackGeneration) -> ambition_platformer2d::content::PackRow<[String]> {
    generation.row(|pack| crate::rules::smash_rules_in(pack).roster.as_slice())
}

/// The demo's copies of characters other packs own: `stand_ins` in
/// `data/smash_rules.ron`. Public so `ambition_app`'s guard ("did every
/// buildable fighter reach the grid") can tell a fighter dropped by a bug
/// from one that stood down.
pub fn stand_ins(packs: &ambition_platformer2d::content::SelectedPacks) -> ambition_platformer2d::content::PackRow<[crate::rules::StandIn]> {
    stand_ins_of(packs.of(&crate::smash_pack::PACK))
}

/// [`stand_ins`] in `generation`: what a caller with no system boundary reads.
pub fn stand_ins_of(generation: ambition_platformer2d::content::PackGeneration) -> ambition_platformer2d::content::PackRow<[crate::rules::StandIn]> {
    generation.row(|pack| crate::rules::smash_rules_in(pack).stand_ins.as_slice())
}

/// The characters a slot can choose between, in this composition.
///
/// [`smash_roster`] filtered to the ids the assembled catalog carries, in
/// roster order. Resolved once at `Startup`: the cast is a composition fact.
///
/// The default is this demo's own fighters, not an empty list, so screen tests
/// without a catalog do not pass over an empty grid.
#[derive(bevy::prelude::Resource, Clone, Debug, PartialEq, Eq)]
pub struct SmashRoster(pub Vec<String>);

/// Each fighter's skins: the looks of it (catalog rows whose `form_of` names
/// it) tagged `smash_skin`, that this composition can draw, in id order.
/// Resolved once at `Startup`, with [`SmashRoster`]. A fighter with none is
/// absent. Only tagged looks: a transform (a power-up form) is not a skin.
/// A skin that is a drawing of its own has its team colours under its own id.
#[derive(bevy::prelude::Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct SmashSkins(pub std::collections::BTreeMap<String, Vec<String>>);

/// The tag that makes a look of a fighter one of its Smash skins.
pub const SMASH_SKIN_TAG: &str = "smash_skin";

/// The tag of a skin in the colour of a team: `<skin>_<palette>`. A team puts
/// it on a fighter that wears `<skin>`. The skin button does not offer it.
pub const SMASH_TEAM_TAG: &str = "smash_team";

impl SmashSkins {
    /// How many skins `fighter` has.
    pub fn count(&self, fighter: &str) -> usize {
        self.0.get(fighter).map_or(0, Vec::len)
    }

    /// The id of `fighter`'s look number `skin` (0 is its own sheet: `None`).
    pub fn look(&self, fighter: &str, skin: u8) -> Option<&str> {
        let index = (skin as usize).checked_sub(1)?;
        self.0.get(fighter)?.get(index).map(String::as_str)
    }

    /// The look of `fighter`, or of the skin of that id, in the first of `palettes` that it has and that nobody in `taken` wears.
    pub fn in_palette<'a>(&self, fighter: &str, palettes: impl IntoIterator<Item = &'a String>, taken: &[String]) -> Option<&str> {
        let looks = self.0.get(fighter)?;
        palettes.into_iter().find_map(|palette| {
            let id = format!("{fighter}_{palette}");
            looks.iter().find(|look| **look == id && !taken.contains(look)).map(String::as_str)
        })
    }

    /// The skins of each fighter of `fighters`, from the catalog's looks.
    pub fn assemble(
        fighters: &SmashRoster,
        catalog: &ambition_platformer2d::character::CharacterCatalog,
        registry: &ambition_platformer2d::character::PreparedCharacterRegistry,
    ) -> Self {
        let mut of: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for fighter in fighters.ids() {
            for id in catalog.forms_of(fighter).filter(|id| registry.get(id).is_some()) {
                let tagged = |tag: &str| catalog.get(id).is_some_and(|row| row.tags.iter().any(|t| t == tag));
                if tagged(SMASH_SKIN_TAG) {
                    of.entry(fighter.to_string()).or_default().push(id.to_string());
                } else if let Some((skin, _palette)) = id.rsplit_once('_').filter(|_| tagged(SMASH_TEAM_TAG)) {
                    of.entry(skin.to_string()).or_default().push(id.to_string());
                }
            }
        }
        Self(of)
    }
}

impl SmashSkins {
    /// Add the looks this ruleset offers a fighter beyond the catalog's own
    /// (`skins` in `smash_rules.ron`): another character's sheet on this
    /// fighter's body, such as a void polygon on its polygon. Only fighters on
    /// the grid, and only looks this composition can draw. They come first:
    /// another character is more of a change than another palette.
    pub fn with_offered(
        mut self,
        fighters: &SmashRoster,
        offered: &std::collections::BTreeMap<String, Vec<String>>,
        registry: &ambition_platformer2d::character::PreparedCharacterRegistry,
    ) -> Self {
        for fighter in fighters.ids() {
            let mut at = 0;
            for look in offered.get(fighter).into_iter().flatten() {
                if registry.get(look).is_none() {
                    continue;
                }
                let looks = self.0.entry(fighter.to_string()).or_default();
                if !looks.contains(look) {
                    looks.insert(at, look.clone());
                    at += 1;
                }
            }
        }
        self
    }
}

/// The ids this demo declares itself: the cast of a composition with no other
/// providers. Both are stand-ins; see [`stand_ins`].
pub const OWN_FIGHTERS: &[&str] = &[crate::SMASH_CHARACTER_ID, crate::SMASH_OPPONENT_ID];

impl Default for SmashRoster {
    fn default() -> Self {
        Self(OWN_FIGHTERS.iter().map(|id| id.to_string()).collect())
    }
}

impl SmashRoster {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&str> {
        self.0.get(index).map(String::as_str)
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// [`smash_roster`] ∩ what this composition can seat, in roster order.
    ///
    /// An id this host cannot seat is dropped, not kept as a hole: a pickable
    /// portrait the match then refuses is worse.
    pub fn assemble(selected_pack: &ambition_platformer2d::content::PreparedContentPack, registry: &ambition_platformer2d::characters::prepared::PreparedCharacterRegistry,
    ) -> Self {
        let present = |id: &str| registry.get(id).is_some();
        Self(
            crate::rules::smash_rules_in(selected_pack).roster.as_slice()
                .iter()
                .filter(|id| present(id))
                .filter(|id| {
                    // A stand-in steps aside once the character it stands in
                    // for is in the composition.
                    !crate::rules::smash_rules_in(selected_pack).stand_ins.as_slice()
                        .iter()
                        .any(|stand_in| &stand_in.copy == *id && present(&stand_in.stands_in_for))
                })
                .cloned()
                .collect(),
        )
    }
}

/// Who is at one slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlotOccupant {
    /// Not participating. It is not a fighter and is not waited for.
    #[default]
    Absent,
    /// A person, driving through one named local input source.
    ///
    /// `device` indexes the local source order: 0 is the primary source (the
    /// keyboard on a desk, pad one on a couch). No two slots may hold the same
    /// index.
    Controller { device: usize },
    /// The machine. Needs no device.
    Cpu,
}

impl SlotOccupant {
    pub fn participates(self) -> bool {
        !matches!(self, SlotOccupant::Absent)
    }

    pub fn is_cpu(self) -> bool {
        matches!(self, SlotOccupant::Cpu)
    }

    pub fn device(self) -> Option<usize> {
        match self {
            SlotOccupant::Controller { device } => Some(device),
            _ => None,
        }
    }
}

/// What a slot has chosen.
///
/// Not a `usize`, because one choice is not a character. `Fighter(i)` indexes
/// [`SmashRoster`]; `Random` indexes nothing and is resolved when the match
/// starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotPick {
    /// This exact fighter, by roster index.
    Fighter(usize),
    /// Surprise me. Resolved when the match starts, not when the square is
    /// clicked.
    Random,
}

impl SlotPick {
    /// The roster index, if this is a committed fighter. `None` for random.
    pub fn fighter(self) -> Option<usize> {
        match self {
            Self::Fighter(index) => Some(index),
            Self::Random => None,
        }
    }

    pub fn is_random(self) -> bool {
        matches!(self, Self::Random)
    }
}

impl From<usize> for SlotPick {
    fn from(index: usize) -> Self {
        Self::Fighter(index)
    }
}

/// One deterministic stream for a match's random squares.
///
/// ADR 0023 forbids ambient RNG, so the caller seeds it. The mixer is the same
/// 64-bit LCG the boss patterns use, kept local.
pub(crate) struct RandomPick(u64);

impl RandomPick {
    pub(crate) fn seeded(seed: u64) -> Self {
        // A zero seed is a real input, and a zero state would make the LCG
        // constant, so mix it once.
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// A uniform index into `0..len`, or `None` for an empty grid.
    pub(crate) fn draw(&mut self, len: usize) -> Option<usize> {
        if len == 0 {
            return None;
        }
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        // The high bits: an LCG's low bits have short periods.
        Some(((self.0 >> 33) % len as u64) as usize)
    }
}

/// What one slot card says.
///
/// Human <-> CPU preserves the current pick because the chair is still active;
/// becoming [`SlotOccupant::Absent`] clears it. Reactivating an undecided card
/// starts on [`SlotPick::Random`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotCard {
    pub occupant: SlotOccupant,
    /// What this slot chose. `None` is the state the match waits on.
    pub pick: Option<SlotPick>,
    /// Which look the chosen fighter is drawn in: 0 is its own sheet, `n` is
    /// the `n`th of its skins ([`SmashSkins`]). A new pick starts on 0.
    pub skin: u8,
    /// The percent this slot's fighter starts every life of the match
    /// on: one of `handicap_choices` (`smash_rules.ron`). The player's, not the
    /// fighter's, so a new pick keeps it; an emptied slot drops it.
    pub handicap: u32,
    /// The team this slot fights for: 0 is none (it fights for itself), and
    /// `n` is the `n`th of `teams` (`smash_rules.ron`). The player's, so a new
    /// pick keeps it; an emptied slot drops it.
    pub team: u8,
    /// The fighter-brain level a CPU at this slot plays at: one of
    /// `cpu_levels` (`smash_rules.ron`). Set to `default_cpu_level` when the
    /// slot first seats a CPU, kept while it stays one, and `0` while nobody
    /// sits here.
    pub cpu_level: u8,
    /// The training dummy that drives this CPU in place of its level: an index
    /// into `dummies` (`smash_rules.ron`).
    pub dummy: Option<u8>,
}

/// The grid's cells: the fighters plus the random square.
///
/// The random square is last, so every fighter keeps its cell index.
impl SmashRoster {
    /// How many cells the grid draws — one per fighter, plus random.
    pub fn cell_count(&self) -> usize {
        self.len() + 1
    }

    /// What clicking cell `index` chooses.
    pub fn cell(&self, index: usize) -> Option<SlotPick> {
        match index {
            _ if index < self.len() => Some(SlotPick::Fighter(index)),
            _ if index == self.len() => Some(SlotPick::Random),
            _ => None,
        }
    }

    /// Which cell the random square is drawn in.
    pub fn random_cell(&self) -> usize {
        self.len()
    }
}

impl SlotCard {
    /// The character this slot has committed to. `None` while the slot is
    /// empty or has not picked. An absent slot answers `None`, so
    /// [`SmashSelect::ready`] can be a count.
    pub fn locked_pick(self) -> Option<SlotPick> {
        self.occupant.participates().then_some(self.pick).flatten()
    }
}

/// The whole screen's decision.
#[derive(bevy::prelude::Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SmashSelect {
    slots: [SlotCard; MAX_SMASH_SEATS],
    /// Do teammates hurt each other in the next match?
    pub team_attack: bool,
    /// Does the next match leave out its stage's hazards?
    pub hazards_off: bool,
}

impl SmashSelect {
    pub fn slot(&self, slot: usize) -> SlotCard {
        self.slots.get(slot).copied().unwrap_or_default()
    }

    pub fn slots(&self) -> impl Iterator<Item = (usize, SlotCard)> + '_ {
        self.slots.iter().copied().enumerate()
    }

    /// Assign one connected input source to one absent match slot.
    ///
    /// This is the single ownership primitive for human seats. It refuses to
    /// steal an occupied card or duplicate a source that already owns another
    /// card; callers choose *which* slot/source pair they are asking for.
    pub fn assign_controller(&mut self, selected_pack: &ambition_platformer2d::content::PreparedContentPack, slot: usize, source: usize) -> bool {
        if slot >= MAX_SMASH_SEATS
            || self.slots[slot].occupant != SlotOccupant::Absent
            || self.slot_driven_by(source).is_some()
        {
            return false;
        }
        self.set_occupant(selected_pack, slot, SlotOccupant::Controller { device: source });
        true
    }

    /// Return this source's slot, claiming the first absent card if needed.
    ///
    /// Character selection uses this path: an unseated connected participant may
    /// move a cursor immediately, and the first A press on a fighter both joins
    /// the lobby and makes that fighter the new slot's choice.
    pub fn slot_for_or_claim(&mut self, selected_pack: &ambition_platformer2d::content::PreparedContentPack, source: usize) -> Option<usize> {
        if let Some(slot) = self.slot_driven_by(source) {
            return Some(slot);
        }
        let slot = self
            .slots
            .iter()
            .position(|card| card.occupant == SlotOccupant::Absent)?;
        self.assign_controller(selected_pack, slot, source).then_some(slot)
    }

    /// Cycle a role button through Human / CPU / Absent.
    ///
    /// On an absent card, prefer the source that pressed the button when that
    /// source is unseated. Otherwise seat the first connected, unseated source;
    /// this is what lets player one enable a card for player two after a second
    /// controller connects. If every connected source is already seated, the
    /// card becomes CPU.
    ///
    /// `Absent` is a lifecycle boundary. Leaving the lobby removes the active
    /// fighter choice; re-entering starts on Random. Controller <-> CPU keeps the
    /// current pick because only the controller policy changed, not the chair.
    pub fn cycle_role(
        &mut self, selected_pack: &ambition_platformer2d::content::PreparedContentPack, slot: usize,
        requesting_source: usize,
        connected_sources: &[usize],
    ) {
        if slot >= MAX_SMASH_SEATS {
            return;
        }
        match self.slots[slot].occupant {
            SlotOccupant::Absent => {
                let next_human = connected_sources
                    .iter()
                    .copied()
                    .filter(|source| self.slot_driven_by(*source).is_none())
                    .min_by_key(|source| (*source != requesting_source, *source));
                if let Some(source) = next_human {
                    let _ = self.assign_controller(selected_pack, slot, source);
                } else {
                    self.set_occupant(selected_pack, slot, SlotOccupant::Cpu);
                }
            }
            SlotOccupant::Controller { .. } => self.set_occupant(selected_pack, slot, SlotOccupant::Cpu),
            SlotOccupant::Cpu => self.set_occupant(selected_pack, slot, SlotOccupant::Absent),
        }
    }

    /// The roster slot this local input source drives, if any.
    ///
    /// A match slot is not an input seat. The select screen keys cursors by
    /// input seat; using that index as the card fails when a CPU sits between
    /// two people:
    ///
    /// ```text
    /// card 0   Controller { device: 0 }
    /// card 1   Cpu
    /// card 2   Controller { device: 1 }   ← the second person
    /// ```
    ///
    /// Pad one reports on seat 1 and would drive card one, the CPU's. Ask this
    /// instead of indexing.
    ///
    /// `None` for an unseated source: a new participant may move a cursor
    /// before taking a card.
    pub fn slot_driven_by(&self, device: usize) -> Option<usize> {
        self.slots
            .iter()
            .position(|card| card.occupant.device() == Some(device))
    }

    /// Put a slot directly into a state, for a screen that has a reason to
    /// (the walkthrough, a test, a future "everyone in" button).
    ///
    /// `Absent` owns the reset rule too: there is no hidden remembered fighter
    /// behind an inactive card. Any active occupant entering an undecided card
    /// starts on Random.
    pub fn set_occupant(&mut self, selected_pack: &ambition_platformer2d::content::PreparedContentPack, slot: usize, occupant: SlotOccupant) {
        if slot >= MAX_SMASH_SEATS {
            return;
        }
        self.slots[slot].occupant = occupant;
        if occupant.participates() {
            if self.slots[slot].pick.is_none() {
                self.slots[slot].pick = Some(SlotPick::Random);
            }
        } else {
            self.slots[slot].pick = None;
            self.slots[slot].skin = 0;
            self.slots[slot].handicap = 0;
            self.slots[slot].team = 0;
            self.slots[slot].cpu_level = 0;
        }
        if occupant != SlotOccupant::Cpu {
            self.slots[slot].dummy = None;
        }
        if occupant == SlotOccupant::Cpu && self.slots[slot].cpu_level == 0 {
            self.slots[slot].cpu_level = crate::rules::smash_rules_in(selected_pack).default_cpu_level;
        }
    }

    /// Set the fighter choice owned by one match slot.
    ///
    /// The index is not bounds-checked: only portraits the layout drew produce
    /// one. [`Self::roster`] drops a pick with no id, so a stale index costs a
    /// seat, not a fighter nobody chose.
    pub fn set_pick(&mut self, slot: usize, pick: impl Into<SlotPick>) {
        if slot < MAX_SMASH_SEATS {
            let pick = Some(pick.into());
            // A skin is a look of one fighter: another fighter starts on its own.
            if self.slots[slot].pick != pick {
                self.slots[slot].skin = 0;
            }
            self.slots[slot].pick = pick;
        }
    }

    /// Show a slot's fighter in its next look: its own sheet, then each of its
    /// `looks` skins, then round again. A slot on random, or with nobody in it,
    /// has no fighter to dress.
    pub fn cycle_skin(&mut self, slot: usize, looks: usize) {
        let Some(card) = self.slots.get_mut(slot) else {
            return;
        };
        if !card.occupant.participates() || !matches!(card.pick, Some(SlotPick::Fighter(_))) {
            return;
        }
        card.skin = ((card.skin as usize + 1) % (looks + 1)) as u8;
    }

    /// Move a slot to the next of `choices` (the handicaps, in the order the
    /// button walks them), round again after the last. A handicap the list no
    /// longer offers steps to the first. An empty slot has nobody to handicap.
    pub fn cycle_handicap(&mut self, slot: usize, choices: &[u32]) {
        let Some(card) = self.slots.get_mut(slot) else {
            return;
        };
        if !card.occupant.participates() || choices.is_empty() {
            return;
        }
        card.handicap = match choices.iter().position(|choice| *choice == card.handicap) {
            Some(at) => choices[(at + 1) % choices.len()],
            None => choices[0],
        };
    }

    /// Move a slot from no team through each of `teams`, and round again. An
    /// empty slot has nobody to put on a team.
    pub fn cycle_team(&mut self, slot: usize, teams: usize) {
        let Some(card) = self.slots.get_mut(slot) else {
            return;
        };
        if card.occupant.participates() {
            card.team = ((usize::from(card.team) + 1) % (teams + 1)) as u8;
        }
    }

    /// Is every participant on one team? Such a match is over as it starts.
    fn one_side(&self) -> bool {
        let mut teams = self.slots.iter().filter(|card| card.occupant.participates()).map(|card| card.team);
        teams.next().is_some_and(|first| first != 0 && teams.all(|team| team == first))
    }

    /// Move a CPU slot to the next of `levels`, then through the `dummies`
    /// training dummies, and round again. A level the list no longer offers
    /// steps to the first. A person's slot has no level to set.
    pub fn cycle_cpu_level(&mut self, slot: usize, levels: &[u8], dummies: usize) {
        let Some(card) = self.slots.get_mut(slot) else {
            return;
        };
        if card.occupant != SlotOccupant::Cpu || levels.is_empty() {
            return;
        }
        if let Some(dummy) = card.dummy {
            let next = dummy + 1;
            card.dummy = (usize::from(next) < dummies).then_some(next);
            if card.dummy.is_none() {
                card.cpu_level = levels[0];
            }
            return;
        }
        if levels.last() == Some(&card.cpu_level) && dummies > 0 {
            card.dummy = Some(0);
            return;
        }
        card.cpu_level = match levels.iter().position(|level| *level == card.cpu_level) {
            Some(at) => levels[(at + 1) % levels.len()],
            None => levels[0],
        };
    }

    /// The character a slot starts on when nothing has been dropped on it yet.
    ///
    /// Slot-indexed, so a solo player who adds one CPU gets Duelist A against
    /// Duelist B with no dragging.
    pub fn seed_pick(&mut self, slot: usize, fighters: &SmashRoster) {
        if slot < MAX_SMASH_SEATS && self.slots[slot].pick.is_none() && !fighters.is_empty() {
            self.slots[slot].pick = Some(SlotPick::Random);
        }
    }

    /// How many slots participate at all.
    pub fn participating(&self) -> usize {
        self.slots
            .iter()
            .filter(|card| card.occupant.participates())
            .count()
    }

    /// How many have a character.
    pub fn decided(&self) -> usize {
        self.slots
            .iter()
            .filter(|card| card.locked_pick().is_some())
            .count()
    }

    /// How many CPUs.
    pub fn cpus(&self) -> usize {
        self.slots
            .iter()
            .filter(|card| card.occupant.is_cpu())
            .count()
    }

    /// Slots a person has decided, as opposed to ones somebody added.
    pub fn humans_decided(&self) -> usize {
        self.slots
            .iter()
            .filter(|card| card.occupant.device().is_some() && card.pick.is_some())
            .count()
    }

    /// Can the battle start?
    ///
    /// Every participating slot has picked, at least two participate, and they
    /// are not all on one team.
    pub fn ready(&self) -> bool {
        self.decided() >= 2 && self.participating() == self.decided() && !self.one_side()
    }

    /// Why the match cannot start: the key of the line the screen puts under
    /// the cards (`smash_text.ron`).
    pub fn blocker(&self) -> Option<&'static str> {
        if self.participating() < 2 {
            Some("select.needs_two")
        } else if self.participating() != self.decided() {
            Some("select.drag_tokens")
        } else if self.one_side() {
            Some("select.one_team")
        } else {
            None
        }
    }

    /// The match this screen decided.
    ///
    /// `None` until [`Self::ready`].
    pub fn roster(
        &self, selected_pack: &ambition_platformer2d::content::PreparedContentPack, fighters: &SmashRoster,
        policy: ambition_platformer2d::input::sources::InputAssignmentPolicy,
    ) -> Option<MatchParticipantRoster> {
        // Declares no floor and knows no repertoires: a kit-less character
        // seated through this wrapper reaches the stage unarmed. Production
        // uses `roster_seeded` with [`crate::smash_seating_melee`].
        self.roster_seeded(selected_pack, 
            fighters,
            &SmashSkins::default(),
            0,
            policy,
            &Default::default(),
            None,
            crate::starting_stocks(selected_pack),
        )
    }

    /// The match this screen decided, with the random squares resolved.
    ///
    /// `seed` is required (ADR 0023: no ambient RNG); this rolls a
    /// deterministic stream from it, so a test can ask for a specific draw.
    ///
    /// The policy is a parameter, as for [`source_name_under`]: what occupant
    /// index zero means (keyboard or first pad) is the policy's answer.
    pub fn roster_seeded(
        &self, selected_pack: &ambition_platformer2d::content::PreparedContentPack, fighters: &SmashRoster,
        // Each fighter's looks, for a slot that chose one.
        skins: &SmashSkins,
        seed: u64,
        policy: ambition_platformer2d::input::sources::InputAssignmentPolicy,
        // Ids whose character authors its own moves; those keep them, and
        // only the rest take the stage's generic kit. A set of ids, not the
        // registry, because the registry needs an `App` to populate and these
        // regressions should not. Empty means nobody authors anything.
        repertoires: &std::collections::BTreeSet<String>,
        // The kit this experience gives a seat whose character states none
        // ([`crate::smash_seating_melee`]). `None` means the engine default.
        // A value, not a rules resource: the seat's kit is settled here so
        // the body has one move authority.
        seating_melee: Option<ambition_platformer2d::character::MeleeActionSpec>,
        // Stated by the caller, not read here: both roads (`smash_roster` and
        // this one) must name the count. See `apply_smash_match_rules`.
        stocks: u32,
    ) -> Option<MatchParticipantRoster> {
        if !self.ready() {
            return None;
        }
        // One stream for the match, advanced once per random seat in slot
        // order. Two random seats can draw the same fighter; a mirror match
        // is a legal outcome.
        let mut rng = RandomPick::seeded(seed);
        let mut roster = MatchParticipantRoster::of(Vec::<String>::new());
        // The rules first: a handicap is a percent, and the ruleset says what
        // 100% is.
        crate::apply_smash_match_rules(selected_pack, &mut roster, stocks);
        let pool = roster.rules.health_pool;
        let dummies = &crate::rules::smash_rules_in(selected_pack).dummies;
        let teams = &crate::rules::smash_rules_in(selected_pack).teams;
        // What each seat before this one looks like, for two people who pick one fighter.
        let mut seen: Vec<String> = Vec::new();
        roster.participants = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(slot, card)| {
                // A pick with no id is dropped, not clamped or panicked: the
                // roster shrank under a decided screen. One fewer seat is
                // better than a fighter nobody chose.
                let (character, skin) = match card.locked_pick()? {
                    SlotPick::Fighter(index) => {
                        let character = fighters.get(index)?;
                        (character, skins.look(character, card.skin))
                    }
                    // A random draw wears the fighter's own look.
                    SlotPick::Random => (fighters.get(rng.draw(fighters.len())?)?, None),
                };
                // A team has a colour. Without one, the second of two who look the same takes
                // another palette. A look that the player chose stays, and a team puts its
                // colour on that look when it has one.
                let team = usize::from(card.team).checked_sub(1).and_then(|at| teams.get(at));
                let in_team = |look: &str| {
                    let palettes = &team?.palettes;
                    skins.in_palette(look, palettes, &seen).or_else(|| skins.in_palette(look, palettes, &[]))
                };
                let skin = skin.and_then(|chosen| in_team(chosen)).or(skin).or_else(|| match team {
                    Some(_) => in_team(character),
                    None if seen.iter().any(|look| look == character) => {
                        skins.in_palette(character, teams.iter().flat_map(|team| &team.palettes), &seen)
                    }
                    None => None,
                });
                seen.push(skin.unwrap_or(character).to_string());
                let authors_its_own = repertoires.contains(character);
                let seat = MatchParticipant::new(character);
                let seat = match skin {
                    Some(skin) => seat.wearing_skin(skin),
                    None => seat,
                };
                let seat = seat
                    // Driven by whoever the screen says is at the slot. An
                    // absent slot stays out; a CPU slot was asked for.
                    .driven_by(match card.occupant {
                        SlotOccupant::Controller { device } => crate::ControllerBinding::Human {
                            source: local_source_under(device, policy),
                        },
                        // The level the card says; a card that never set one
                        // (only a fixture that writes the state directly)
                        // plays the stage's own policy.
                        _ => crate::ControllerBinding::Cpu {
                            brain_profile: Some(match (card.dummy.and_then(|at| dummies.get(usize::from(at))), card.cpu_level) {
                                (Some(dummy), _) => dummy.policy.clone(),
                                (None, 0) => crate::SMASH_DUELIST_BRAIN.to_string(),
                                (None, level) => format!("{}_l{level}", crate::SMASH_DUELIST_BRAIN),
                            }),
                        },
                    })
                    // The kit this match gives seats with none, below.
                    .on_team(match team {
                        Some(team) => team.label.clone(),
                        None => format!("seat {}", slot + 1),
                    })
                    .with_starting_damage(handicap_damage(card.handicap, pool));
                Some(match (authors_its_own, seating_melee.clone()) {
                    // Its own repertoire outranks any floor.
                    (true, _) => seat,
                    // The experience grants one: hand it over.
                    (false, Some(melee)) => {
                        let mut kit = ambition_platformer2d::character::ActionSet::default();
                        kit.melee = Some(melee);
                        seat.with_action_set(kit)
                    }
                    // The experience grants nothing and the character says
                    // nothing: leave the seat bare. Only fixtures reach this.
                    (false, None) => seat,
                })
            })
            .collect();
        ring_the_teams(selected_pack, &mut roster);
        roster.rules.friendly_fire = Some(self.team_attack);
        // Publish under this experience, so another stage's teardown of "the
        // roster" does not remove this one.
        Some(roster.published_by(crate::SMASH_EXPERIENCE))
    }
}

/// Ring each team member's off-screen bubble in its team's colour. A seat on no
/// team keeps its own.
pub fn ring_the_teams(selected_pack: &ambition_platformer2d::content::PreparedContentPack, roster: &mut MatchParticipantRoster) {
    let Some(bubble) = roster.rules.cast_framing.as_mut().and_then(|framing| framing.bubble.as_mut()) else {
        return;
    };
    let teams = &crate::rules::smash_rules_in(selected_pack).teams;
    for (seat, ring) in roster.participants.iter().zip(&mut bubble.rings) {
        if let Some(team) = teams.iter().find(|team| seat.team.as_ref() == Some(&team.label)) {
            ring[..3].copy_from_slice(&team.color);
        }
    }
}

/// The damage a handicap of `percent` starts a fighter on, in match health
/// units. The ruleset's pool is 100%; a ruleset with no pool measures percent
/// against 100, the unit Smash's own pool uses. Rounded to the nearest unit.
pub fn handicap_damage(percent: u32, pool: Option<i32>) -> i32 {
    let pool = i64::from(pool.unwrap_or(100));
    ((i64::from(percent) * pool + 50) / 100) as i32
}

/// Which input device a slot's person holds, as text (for debugging a couch
/// match).
///
/// Derived from the same authorities that chose the index (the device order
/// and the policy), not a second table. The keyboard
/// is device zero only under the multi-source policies; `UnifiedPrimary` has
/// no keyboard seat. That is why the policy is a parameter.
pub fn source_name_under(selected_pack: &ambition_platformer2d::content::PreparedContentPack, device: usize,
    devices: &ambition_platformer2d::input::LocalDeviceOrder,
    policy: ambition_platformer2d::input::sources::InputAssignmentPolicy,
) -> String {
    match local_source_under(device, policy) {
        ambition_platformer2d::actor::LocalInputSource::Keyboard => crate::text::line(selected_pack, "select.keyboard"),
        // A slot for an unplugged pad still names that pad; that is more
        // useful for debugging than hiding the gap.
        ambition_platformer2d::actor::LocalInputSource::Pad(pad)
            if devices.pad(pad as usize).is_some() =>
        {
            crate::text::smash_text_in(selected_pack).fill("select.pad", &[("number", &(pad + 1))])
        }
        ambition_platformer2d::actor::LocalInputSource::Pad(pad) => {
            crate::text::smash_text_in(selected_pack).fill("select.pad_missing", &[("number", &(pad + 1))])
        }
        // A lobby hand names a fixed source (`source_for_seat`); the shared and
        // claimed sources are a running game's, and a lobby never names them.
        ambition_platformer2d::actor::LocalInputSource::Shared => crate::text::line(selected_pack, "select.keyboard"),
        ambition_platformer2d::actor::LocalInputSource::Claimed => {
            crate::text::smash_text_in(selected_pack).fill("select.pad_missing", &[("number", &(device + 1))])
        }
    }
}

/// Which source a slot's occupant number names, under a stated policy. The
/// label and the roster must use this same mapping.
///
/// It is the input crate's mapping for a seat with no declared plan
/// (`source_for_seat`), which is also what gives each lobby hand its pad. So a
/// hand, its label and the roster it publishes name one controller.
pub fn local_source_under(
    device: usize,
    policy: ambition_platformer2d::input::sources::InputAssignmentPolicy,
) -> ambition_platformer2d::actor::LocalInputSource {
    use ambition_platformer2d::input::sources::{keyboard_owner_for, source_for_seat, KeyboardOwner};
    // The lobby's keyboard owner. Any count of two or more asks the policy.
    let keyboard_owner = keyboard_owner_for(policy, KeyboardOwner::default(), MAX_SELECT_SOURCES);
    source_for_seat(keyboard_owner, device as u8)
}

/// Whether the source a lobby hand names is there: the keyboard always, a pad
/// while it is connected. A hand whose pad is unplugged is not drawn and
/// cannot be given a slot.
pub fn source_is_present(
    device: usize,
    devices: &ambition_platformer2d::input::LocalDeviceOrder,
    policy: ambition_platformer2d::input::sources::InputAssignmentPolicy,
) -> bool {
    match local_source_under(device, policy) {
        ambition_platformer2d::actor::LocalInputSource::Keyboard => true,
        ambition_platformer2d::actor::LocalInputSource::Pad(pad) => {
            devices.pad(pad as usize).is_some()
        }
        // Not lobby sources; see `source_name_under`.
        ambition_platformer2d::actor::LocalInputSource::Shared => true,
        ambition_platformer2d::actor::LocalInputSource::Claimed => false,
    }
}

#[cfg(test)]
mod tests;
