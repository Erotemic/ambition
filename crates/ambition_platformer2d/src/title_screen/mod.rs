//! The title screen: the launcher's menu over a scene that drifts.
//!
//! The scene is the parallax art of the game the cursor is on. Its four
//! layers drift at four speeds, and a move of the cursor fades one scene into
//! the next. A game with no scene has a flat colour there
//! ([`TitleLook::colour`]).
//!
//! Presentation only: the launcher's rows, cursor and input
//! are `ambition_game_shell`'s, and this reads them. The art is the published
//! parallax layers of each biome. Nothing here is drawn by code.
//!
//! A device with no budget for parallax (`ParallaxBudget::enabled`) has no
//! backdrop. The menu keeps its title-screen shape there, on its usual dark
//! window.
//!
//! The menu itself is the flat renderer's (`ambition_menu`), which draws each
//! menu of the app the same way. [`style_the_launcher_menu`] gives the one on
//! the title screen its shape: a narrow glass window with round corners, rows
//! with round corners and a thin edge, and an edge on the cursor's row that
//! breathes. It changes the shape and the edges only. The fill of a row and
//! the colour of its text stay the renderer's, so the cursor is gold here as
//! it is in each other menu.

mod look;
#[cfg(feature = "title_screen")]
mod screen;

pub use look::*;
#[cfg(feature = "title_screen")]
pub use screen::*;
