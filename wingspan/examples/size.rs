fn main() {
    println!("GameState: {} bytes", std::mem::size_of::<wingspan::GameState>());
    println!("Player: {} bytes", std::mem::size_of::<wingspan::state::Player>());
    println!("Frame: {} bytes", std::mem::size_of::<wingspan::frame::Frame>());
    println!("CardSet: {} bytes", std::mem::size_of::<wingspan::cardset::CardSet>());
}
