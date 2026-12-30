//! Date and time of day where the player is.

/// Year, month, day, hour, minute and second.
pub type Local = [u32; 6];

#[cfg(unix)]
pub fn local() -> Local {
    // SAFETY: both calls only write to what they are given.
    let t = unsafe {
        let now = libc::time(core::ptr::null_mut());
        let mut t: libc::tm = core::mem::zeroed();
        libc::localtime_r(&now, &mut t);
        t
    };
    [t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec].map(|n| n.max(0) as u32)
}

#[cfg(windows)]
pub fn local() -> Local {
    // SAFETY: the call only fills the structure.
    let t = unsafe {
        let mut t = core::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t
    };
    [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond].map(u32::from)
}

/// A browser tells how many minutes its place is ahead when the game starts.
#[cfg(target_family = "wasm")]
pub fn local() -> Local {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let ahead = std::env::var("FORGER_CLOCK").ok().and_then(|m| m.parse::<i64>().ok()).unwrap_or(0);
    of(now + ahead.clamp(-1440, 1440) * 60)
}

/// The date of a number of seconds since 1970.
#[cfg(any(test, target_family = "wasm"))]
fn of(seconds: i64) -> Local {
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Years that begin in March have the odd day at their end.
    let z = days + 719_468;
    let (era, day) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (day, month) = (day - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    let year = year + era * 400 + i64::from(month <= 2);
    [year, month, day, rest / 3600, rest / 60 % 60, rest % 60].map(|n| n.max(0) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_those_of_the_calendar() {
        assert_eq!(of(0), [1970, 1, 1, 0, 0, 0]);
        assert_eq!(of(951_827_696), [2000, 2, 29, 12, 34, 56]);
        assert_eq!(of(1_798_761_599), [2026, 12, 31, 23, 59, 59]);
        assert_eq!(of(1_798_761_600), [2027, 1, 1, 0, 0, 0]);
    }

    #[test]
    fn here_is_at_most_a_day_away_from_there() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        let here = local();
        assert!([-86_400, 0, 86_400].iter().any(|d| of(now + d)[..3] == here[..3]), "{here:?}");
    }
}
