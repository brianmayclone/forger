//! A page is always as new as the server, so there is nothing to do.

pub fn hand_over(game: impl FnOnce() -> bool) -> bool {
    game()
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

pub fn automatic(_: bool) {}
pub fn retry() {}
pub fn status() -> super::Status {
    super::Status::Idle
}
