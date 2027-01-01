//! The colours of a portal in the rooms of one game.

use ambition_platformer2d_shared_tangle::gameplay_presentation::{Hex, PortalColors};
use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
use ambition_portal2d::{PortalChannel, PortalChannelColor, PortalGunColor, LINK_CHANNEL_FIRST};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// The colours that the game of a room states, or none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PortalColorsRule(pub Option<PortalColors>);

impl From<Option<PortalColors>> for PortalColorsRule {
    fn from(stated: Option<PortalColors>) -> Self { Self(stated) }
}

/// How far the light core goes from the colour of the rim to white.
const CORE_TO_WHITE: f32 = 0.6;

impl PortalColorsRule {
    fn stated(&self, channel: PortalChannel) -> Option<Hex> {
        let colors = self.0.as_ref()?;
        // The colour of an end of the pair with the number `pair`.
        let numbered = |pair: u8, second: bool| {
            let row = usize::from(pair).checked_rem(colors.pairs.len())?;
            let (a, b) = colors.pairs[row];
            Some(if second { b } else { a })
        };
        match channel {
            PortalChannel::Gun(PortalGunColor::BLUE) => colors.blue,
            PortalChannel::Gun(PortalGunColor::ORANGE) => colors.orange,
            PortalChannel::Gun(gun) => numbered(gun.pair() - 1, gun.is_end_b()),
            PortalChannel::Authored(color) => match color {
                PortalChannelColor::Purple => colors.purple,
                PortalChannelColor::Yellow => colors.yellow,
                PortalChannelColor::Teal => colors.teal,
                PortalChannelColor::Red => colors.red,
                PortalChannelColor::Green => colors.green,
                PortalChannelColor::Magenta => colors.magenta,
                PortalChannelColor::Cyan => colors.cyan,
                PortalChannelColor::Rose => colors.rose,
                // The pairs of links are counted from the first link.
                PortalChannelColor::Indexed(n) => numbered(n.checked_sub(LINK_CHANNEL_FIRST).unwrap_or(n) / 2, n % 2 == 1),
            },
        }
    }

    /// `(rim, core)` of `channel`: the game's colour with a core made from it,
    /// or [`PortalChannel::display`].
    pub fn display(&self, channel: PortalChannel) -> (Color, Color) {
        let Some(Hex([r, g, b, a])) = self.stated(channel) else { return channel.display() };
        let light = |part: f32| part + (1.0 - part) * CORE_TO_WHITE;
        (Color::srgba(r, g, b, a), Color::srgba(light(r), light(g), light(b), a))
    }
}

/// Reads the portal colours of each live room.
#[derive(SystemParam)]
pub struct PortalPalette<'w> {
    rooms: Option<Res<'w, crate::LiveRoomRules<PortalColorsRule>>>,
}

impl PortalPalette<'_> {
    /// The colours in `room`. A room with no row has the engine's.
    pub fn of(&self, room: LiveRoomInstance) -> &PortalColorsRule {
        static OF_THE_ENGINE: PortalColorsRule = PortalColorsRule(None);
        let rooms = self.rooms.as_deref().map_or(&[][..], |rooms| &rooms.0);
        rooms.iter().find(|(live, _)| *live == room).map_or(&OF_THE_ENGINE, |(_, colors)| colors)
    }
}
