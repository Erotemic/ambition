//! What Outlander shows after two seconds, as a PNG file, with no window.
//! `cargo run --features picture --bin outlander_picture -- outlander.png`

fn main() {
    let file = std::env::args().nth(1).unwrap_or_else(|| "outlander.png".to_string());
    if let Err(error) = outlander::picture(file.into(), 120) {
        eprintln!("outlander picture: {error}");
        std::process::exit(1);
    }
}
