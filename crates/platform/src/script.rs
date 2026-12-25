//! Plays input from a file, for tests without a person. FORGER_SCRIPT names
//! it. Every line has a time in milliseconds after the start and a deed:
//!
//! ```text
//! 9000 picture title.png
//! 9100 move 400 300      mouse to a place of the picture
//! 9200 click             or: click 2, press 1, release 1
//! 9300 key Escape        or: down w, up w, type hello
//! 9400 turn 120 0        mouse while the game holds it
//! 9500 quit
//! ```

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Instant;

use crate::window::{key_named, Event};

pub enum Deed {
    Input(Event),
    Move(i32, i32),
    Picture(PathBuf),
}

pub struct Script {
    begin: Instant,
    deeds: VecDeque<(u64, Deed)>,
}

fn key(down: bool, name: &str) -> Option<Deed> {
    let mut letters = name.chars();
    let (key, ch) = match (letters.next()?, letters.next()) {
        (c, None) => (c as u32, c as u32),
        _ => key_named(name)?,
    };
    Some(Deed::Input(Event::Key { down, key, ch, modifiers: 0 }))
}

fn read(line: &str) -> Option<(u64, Vec<Deed>)> {
    let (at, rest) = line.split_once(char::is_whitespace)?;
    let (deed, rest) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
    let mut numbers = rest.split_whitespace().map_while(|n| n.parse::<i32>().ok());
    let press = |down, button| Deed::Input(Event::Button { down, button });
    let deeds = match deed {
        "move" => vec![Deed::Move(numbers.next()?, numbers.next()?)],
        "turn" => vec![Deed::Input(Event::Motion(numbers.next()?, numbers.next()?))],
        "wheel" => vec![Deed::Input(Event::Wheel(numbers.next()?))],
        "press" => vec![press(true, numbers.next().unwrap_or(1) as u32)],
        "release" => vec![press(false, numbers.next().unwrap_or(1) as u32)],
        "click" => {
            let button = numbers.next().unwrap_or(1) as u32;
            vec![press(true, button), press(false, button)]
        }
        "down" => vec![key(true, rest)?],
        "up" => vec![key(false, rest)?],
        "key" => vec![key(true, rest)?, key(false, rest)?],
        "type" => rest.chars().filter_map(|c| key(true, c.encode_utf8(&mut [0; 4]))).collect(),
        "picture" => vec![Deed::Picture(rest.into())],
        "quit" => vec![Deed::Input(Event::Close)],
        _ => return None,
    };
    Some((at.parse().ok()?, deeds))
}

impl Script {
    pub fn load() -> Option<Self> {
        let text = std::fs::read_to_string(std::env::var_os("FORGER_SCRIPT")?).ok()?;
        let mut deeds = VecDeque::new();
        for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
            match read(line) {
                Some((at, all)) => deeds.extend(all.into_iter().map(|d| (at, d))),
                None => crate::say!("script: not understood: {line}"),
            }
        }
        Some(Self { begin: Instant::now(), deeds })
    }

    /// What is due now.
    pub fn next(&mut self) -> Option<Deed> {
        let now = self.begin.elapsed().as_millis() as u64;
        (self.deeds.front()?.0 <= now).then(|| self.deeds.pop_front().map(|d| d.1))?
    }
}
