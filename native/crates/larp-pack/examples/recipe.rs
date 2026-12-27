//! `cargo run -p larp-pack --example recipe -- nvidia-32+half`: what the programs of a pack for that card come from, line by line
//! (`render.pack.from`, to see why a pack is not taken).
fn main() {
    let card = std::env::args().nth(1).expect("a card, as nvidia-32+half");
    println!("{}", larp_pack::recipe(card.parse().expect("a card, as nvidia-32+half")));
}
