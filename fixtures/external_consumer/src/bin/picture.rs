//! What Outlander shows after two seconds, as a PNG file, with no window.
//! `cargo run --features picture --bin outlander_picture -- outlander.png [--title | --panel list|ask|grid|cards] [--theme engine.paper]`

use ambition_platformer2d::world::panels::PanelKind;
use outlander::Scene;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let after = |word: &str| words.iter().position(|other| other == word).and_then(|at| words.get(at + 1)).map(String::as_str);
    let file = words.first().cloned().unwrap_or_else(|| "outlander.png".to_string());
    let scene = match after("--panel") {
        _ if words.iter().any(|word| word == "--title") => Scene::Title,
        None => Scene::Room,
        Some("ask") => Scene::Panel(PanelKind::Ask),
        Some("grid") => Scene::Panel(PanelKind::Grid { columns: 3 }),
        Some("cards") => Scene::Panel(PanelKind::Cards),
        Some(_) => Scene::Panel(PanelKind::List),
    };
    if let Err(error) = outlander::picture(file.into(), 120, scene, after("--theme")) {
        eprintln!("outlander picture: {error}");
        std::process::exit(1);
    }
}
