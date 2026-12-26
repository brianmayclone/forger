//! A page is always as new as the server, so there is nothing to do.

pub fn hand_over(game: impl FnOnce()) {
    game();
}

pub fn restart() -> bool {
    false
}

pub fn possible() -> bool {
    false
}

pub fn look() {}

pub fn ready() -> bool {
    false
}
