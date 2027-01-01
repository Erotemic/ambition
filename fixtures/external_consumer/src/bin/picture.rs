//! What Outlander shows after two seconds, as a PNG file, with no window.
//! `cargo run --features picture --bin outlander_picture -- outlander.png [--title | --panel shop|list|ask|grid|cards] [--theme engine.paper] [--first] [--walk TICKS]`

use ambition_platformer2d::world::panels::PanelKind;
use outlander::Scene;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let after = |word: &str| words.iter().position(|other| other == word).and_then(|at| words.get(at + 1)).map(String::as_str);
    let has = |word: &str| words.iter().any(|other| other == word);
    let file = words.first().cloned().unwrap_or_else(|| "outlander.png".to_string());
    let scene = match after("--panel") {
        _ if has("--title") => Scene::Title,
        None => Scene::Room,
        Some("shop") => Scene::Shop,
        Some("ask") => Scene::Panel(PanelKind::Ask),
        Some("grid") => Scene::Panel(PanelKind::Grid { columns: 3 }),
        Some("cards") => Scene::Panel(PanelKind::Cards),
        Some(_) => Scene::Panel(PanelKind::List),
    };
    // How many ticks the player walks before the picture.
    let walk = after("--walk").and_then(|ticks| ticks.parse().ok()).unwrap_or(0);
    if let Err(error) = outlander::picture(file.into(), 120, walk, scene, has("--first"), after("--theme")) {
        eprintln!("outlander picture: {error}");
        std::process::exit(1);
    }
}
