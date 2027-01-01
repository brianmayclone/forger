//! Display choices of the game window. Native handles stay in the platform.
pub use forger_platform::display::{changes_modes, points, refresh_millihertz, screens, set_magnify as magnify, shape, wear, Mode, Screen, Shape};

/// Cap the drawing timer. The simulation computes its own steps from elapsed time.
pub fn limit(hertz: Option<u32>) {
    crate::events::limit(hertz);
}
