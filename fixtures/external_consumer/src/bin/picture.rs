//! What Outlander shows after two seconds, as a PNG file, with no window.
//! `cargo run --features picture --bin outlander_picture -- outlander.png [--title] [--first] [--walk=TICKS]`

fn main() {
    let file = std::env::args().nth(1).unwrap_or_else(|| "outlander.png".to_string());
    let title = std::env::args().any(|word| word == "--title");
    let first = std::env::args().any(|word| word == "--first");
    // How many ticks the player walks before the picture.
    let walk = std::env::args().find_map(|word| word.strip_prefix("--walk=")?.parse().ok()).unwrap_or(0);
    if let Err(error) = outlander::picture(file.into(), 120, walk, title, first) {
        eprintln!("outlander picture: {error}");
        std::process::exit(1);
    }
}
