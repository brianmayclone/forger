//! Date and time of day of the system.

pub struct DateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// Date and time of day here and now.
pub fn now() -> DateTime {
    let [year, month, day, hour, minute, second] = forger_platform::clock::local();
    DateTime { year: year as i32, month, day, hour, minute, second }
}
