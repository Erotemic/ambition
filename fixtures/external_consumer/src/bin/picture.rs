//! What Outlander shows after two seconds, as a PNG file, with no window.
//! `cargo run --features picture --bin outlander_picture -- outlander.png [--title]`

fn main() {
    let file = std::env::args().nth(1).unwrap_or_else(|| "outlander.png".to_string());
    let title = std::env::args().any(|word| word == "--title");
    if let Err(error) = outlander::picture(file.into(), 120, title) {
        eprintln!("outlander picture: {error}");
        std::process::exit(1);
    }
}
