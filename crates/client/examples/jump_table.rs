//! Writes `art/jumps.toml`, how each ground sprite jumps a cliff in a match, from its frames
//! (`autorts_client::jumps::table`): after a sprite's jump, landing, walk or standing pictures
//! change, or a new one comes in.
//!
//! `cargo run -p autorts-client --release --example jump_table`

fn main() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../art/jumps.toml");
    let text = autorts_client::jumps::table(autorts_client::sprites::SpriteSet::shared());
    std::fs::write(path, &text).unwrap_or_else(|e| panic!("{path}: {e}"));
    println!("{path}: {} sprites", text.matches("\n[").count());
}
