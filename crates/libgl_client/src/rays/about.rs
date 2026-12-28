//! What the game says and hears about pictures that become larger, the same
//! with and without a card that can do it.

/// A picture that shall become larger.
#[derive(Clone, Copy)]
pub struct Small {
    /// Framebuffer of the finished colours.
    pub color: u32,
    /// Framebuffer of four half numbers: the way to where the point was, in
    /// points to the right and down, 1 at the eye to 0 far away, and 1 for
    /// what moves by itself.
    pub about: u32,
    pub size: [u32; 2],
    pub large: [u32; 2],
    /// 0 the same size, 1 fine, 2 fast.
    pub quality: u8,
    /// How far aside the contents are, in points to the right and down.
    pub aside: [f32; 2],
    pub fresh: bool,
    pub milliseconds: f32,
}

/// Who has to be named for it: a line for the start, and more for the page
/// about the game.
pub struct Maker {
    pub short: &'static str,
    pub about: &'static [&'static str],
}
