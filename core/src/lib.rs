//! Everything of Questie that does not need the engine: what the player knows, the window, the heroes.
//! The plugin gives it the journal and the input, and draws the triangles that come back.
pub mod atlas;
pub mod draw;
pub mod game;
mod page;
pub mod ui;
mod views;

use atlas::Atlas;
use draw::Vertex;
use game::*;
use std::path::PathBuf;
use ui::*;

pub struct Core {
    pub atlas: Atlas,
    pub game: Game,
    pub ui: Ui,
    pub open: bool,
    out: Vec<Vertex>,
    /// Input that has come since the last picture
    input: Input,
    /// The journal that is just being told
    topics: Vec<Topic>,
}

/// The quests of the games that the reader knows.
pub fn web(game: &str, icons: &[String]) -> Web {
    let text = match game {
        "g1" => include_str!("../web/g1.tsv"),
        "g2" => include_str!("../web/g2.tsv"),
        "archolos" => include_str!("../web/archolos.tsv"),
        _ => "",
    };
    Web::parse(text, icons)
}

fn scale(height: f32) -> f32 {
    (height / 1000.0).clamp(0.72, 2.2)
}

impl Core {
    pub fn new(game: &str, polish: bool, height: f32, file: Option<PathBuf>) -> Core {
        let atlas = Atlas::new(scale(height));
        let game = Game::new(web(game, &atlas.icons), file);
        let ui = Ui::new(polish, game.all.view, game.all.spoilers);
        Core { atlas, game, ui, open: false, out: vec![], input: Input::default(), topics: vec![] }
    }

    pub fn journal(&mut self, topics: Vec<Topic>) {
        self.game.journal(topics);
        if let Some((q, text)) = self.game.fresh.take() {
            self.ui.news(q, text);
        }
    }

    pub fn show(&mut self) {
        self.open = true;
        self.input = Input { x: self.input.x, y: self.input.y, ..Default::default() };
        self.ui.open(&self.game);
    }

    pub fn frame(&mut self, w: f32, h: f32, dt: f32, tracker: bool, messages: bool) -> &[Vertex] {
        // Another resolution needs letters of another size
        if (scale(h) - self.atlas.scale).abs() > 0.001 {
            self.atlas = Atlas::new(scale(h));
        }
        let mut out = std::mem::take(&mut self.out);
        out.clear();
        self.out = if self.open {
            let out = self.ui.frame(&mut self.game, &self.atlas, w, h, dt, &self.input, out);
            self.input.keys.clear();
            self.input.text.clear();
            self.input.wheel = 0.0;
            if self.ui.close {
                self.open = false;
            }
            out
        } else {
            self.ui.overlay(&self.game, &self.atlas, w, h, dt, tracker, messages, out)
        };
        &self.out
    }

    pub fn input(&mut self) -> &mut Input {
        &mut self.input
    }
}

pub mod ffi;
