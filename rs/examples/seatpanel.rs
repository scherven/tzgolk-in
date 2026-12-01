//! Print the Players panel with four agents seated, so the key letters and
//! the legend can be read without a terminal.
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use tzolkin::eval::Ranking;
use tzolkin::game::Game;
use tzolkin::ui::{self, App, MoveSource, Seats};

fn main() {
    const CHAMP: &str = "mcts8192/heuristic:pt=1:pmin=2:cp=0.02";
    const TILTED: &str = "mcts8192/heuristic:pt=1:pmin=2:cp=0.02:tilt=agri:tiltk=12";
    for &(w, h) in &[(132u16, 44u16), (100, 30)] {
        let game = Game::new(7);
        let p = game.state.current;
        let ranking = tzolkin::eval::rank_all(&game.state, p, 10);
        let app = App {
            game,
            seats: Seats::named([TILTED, TILTED, CHAMP, CHAMP]),
            thinking: None,
            last_decisions: Vec::new(),
            last_played: None,
            ranking,
            selected: 0,
            source: MoveSource::Full,
            autoplay: false,
            status: String::new(),
            focus: None,
        };
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ui::draw(f, &app)).unwrap();
        let buf = term.backend().buffer();
        println!("===== {w}x{h} =====");
        for y in 0..h {
            let row: String = (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect();
            if row.contains("Players") || row.contains(" R") || row.contains("tilt")
                || row.trim_start().starts_with('│') && row.contains("corn")
            {
                println!("{}", row.trim_end());
            }
        }
        println!();
    }
}
