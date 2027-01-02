//! Keeps phones cool, as web/pace.js does in browsers: a limit for the
//! pictures per second, fewer where nothing happens, and less detail if the
//! phone does not reach the limit.

/// As many as in `touch/detail.rs` of the game.
const LEVELS: u32 = 6;
/// A careful beginning, better comes by itself.
const FIRST: u32 = 2;
/// Pictures per second in menus, and in a world nobody touches for a while.
const CALM: f64 = 20.0;
const ASLEEP: f64 = 15.0;
const SLEEP: f64 = 60_000.0;
/// Milliseconds to watch at a time, and to let a change or a new world settle.
const WATCH: f64 = 3000.0;
const SETTLE: f64 = 4000.0;
/// Milliseconds without trouble before more detail is tried, and the most.
const TRY: f64 = 15_000.0;
/// The same at the very first start, which finds out what this phone can do.
const MEASURE: f64 = 3000.0;
const LONGEST: f64 = 600_000.0;

const WORLD: u32 = 1;
const SEAT: u32 = 1 << 4;
/// Supplies, writing and reading.
const BUSY: u32 = 0b1110;

pub struct Pace {
    pub level: u32,
    /// Pictures per second of the screen.
    pub screen: f64,
    /// How hot Android calls the phone, from 0 to 6.
    pub heat: u32,
    /// A weak phone shows 30 good pictures instead of more poor ones.
    half: bool,
    last: f64,
    before: f64,
    touched: f64,
    wait: f64,
    raised: f64,
    good: Option<f64>,
    until: f64,
    spent: f64,
    pictures: f64,
}

impl Pace {
    pub fn new(kept: Option<u32>, now: f64) -> Self {
        let kept = kept.filter(|l| *l < LEVELS);
        let (level, wait) = kept.map_or((FIRST, MEASURE), |l| (l, TRY));
        Self { level, screen: 60.0, heat: 0, half: false, last: now - 1e6, before: now - 1e6, touched: now, wait, raised: now - 1e9, good: None, until: now + SETTLE, spent: 0.0, pictures: 0.0 }
    }

    fn settle(&mut self, until: f64) {
        (self.until, self.spent, self.pictures) = (until, 0.0, 0.0);
    }

    /// Somebody touched the picture.
    pub fn moved(&mut self, now: f64) {
        self.touched = now;
    }

    /// Milliseconds until the next picture is wanted. `asked` is the limit that
    /// the player chose, and 256 more if details may be left out.
    pub fn left(&self, now: f64, situation: u32, asked: u32) -> f64 {
        (self.last + 1000.0 / self.limit(now, situation, asked) - now).max(0.0)
    }

    fn plays(situation: u32) -> bool {
        situation & WORLD != 0 && situation & BUSY == 0
    }

    fn sleeps(&self, now: f64, situation: u32) -> bool {
        Self::plays(situation) && situation & SEAT == 0 && now - self.touched > SLEEP
    }

    fn limit(&self, now: f64, situation: u32, asked: u32) -> f64 {
        let most = self.most(asked);
        let calm = if !Self::plays(situation) { CALM } else if self.sleeps(now, situation) { ASLEEP } else { most };
        most.min(calm)
    }

    fn most(&self, asked: u32) -> f64 {
        let most = if asked & 255 == 0 { self.screen } else { ((asked & 255) as f64).min(self.screen) };
        // Android slows a hot phone down soon, and then it would stutter.
        if self.heat >= 3 || self.half && asked >= 256 { most.min(30.0) } else { most }
    }

    /// Less detail the hotter it gets, from "moderate" on.
    fn best(&self) -> u32 {
        LEVELS - 1 - self.heat.saturating_sub(1).min(3)
    }

    /// A picture begins. True if there is another level of detail from now on.
    pub fn begin(&mut self, now: f64, situation: u32, asked: u32) -> bool {
        let (step, old) = (1000.0 / self.limit(now, situation, asked), self.level);
        self.last = if now - self.last < 2.0 * step { self.last + step } else { now };
        let gap = now - self.before;
        self.before = now;
        if asked < 256 {
            // As the player has chosen, whatever it costs.
            self.change(LEVELS as i32 - 1, now);
            self.settle(now + SETTLE);
        } else if !Self::plays(situation) || self.sleeps(now, situation) || gap > 1000.0 {
            self.settle(now + SETTLE);
        } else if now > self.until {
            self.watch(now, gap, self.most(asked));
        }
        if asked >= 256 && self.level > self.best() {
            self.change(self.best() as i32, now);
            self.good = Some(now);
        }
        self.level != old
    }

    fn watch(&mut self, now: f64, gap: f64, most: f64) {
        self.spent += gap;
        self.pictures += 1.0;
        if self.spent < WATCH {
            return;
        }
        let part = self.pictures * 1000.0 / self.spent / most;
        (self.spent, self.pictures) = (0.0, 0.0);
        let good = *self.good.get_or_insert(now);
        if part < 0.85 {
            // More was too much, so the next try comes later.
            if now - self.raised < 2.0 * TRY {
                self.wait = LONGEST.min(self.wait.max(TRY) * 2.0);
            }
            self.good = Some(now);
            self.wait = self.wait.max(TRY);
            if self.level <= 2 && most > 40.0 {
                self.half = true;
                self.settle(now + SETTLE);
                return;
            }
            self.change(self.level as i32 - if part < 0.5 { 2 } else { 1 }, now);
        } else if part < 0.94 {
            self.good = Some(now);
        } else if now - good >= self.wait && self.level < self.best() {
            (self.good, self.raised) = (Some(now), now);
            self.change(self.level as i32 + 1, now);
        }
    }

    fn change(&mut self, level: i32, now: f64) {
        let level = level.clamp(0, LEVELS as i32 - 1) as u32;
        if level != self.level {
            self.level = level;
            self.settle(now + SETTLE / 2.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays on a phone that needs so many milliseconds per picture at each
    /// level. Gives the level at the end and the pictures per second.
    fn play(costs: [f64; 6], situation: u32, asked: u32, seconds: f64) -> (u32, f64) {
        let (mut now, mut pace, mut pictures) = (0.0, Pace::new(None, 0.0), 0.0);
        while now < seconds * 1000.0 {
            pace.moved(now);
            now += pace.left(now, situation, asked);
            pace.begin(now, situation, asked);
            now += costs[pace.level as usize];
            pictures += 1.0;
        }
        (pace.level, pictures / seconds)
    }

    #[test]
    fn strong_phones_get_everything_and_weak_ones_stay_fluent() {
        let (level, rate) = play([10.0; 6], WORLD, 256 + 30, 200.0);
        assert!(level == 5 && (29.0..31.0).contains(&rate), "{level} {rate}");
        let (level, rate) = play([25.0, 30.0, 60.0, 80.0, 90.0, 99.0], WORLD, 256 + 30, 200.0);
        assert!(level <= 1 && rate > 26.0, "{level} {rate}");
    }

    #[test]
    fn menus_need_few_pictures_and_choices_count() {
        assert!(play([5.0; 6], 0, 256 + 60, 20.0).1 < 21.0);
        // Without permission to leave things out everything stays.
        assert_eq!(play([90.0; 6], WORLD, 30, 60.0).0, 5);
    }

    #[test]
    fn weak_phones_show_fewer_but_better_pictures() {
        let (level, rate) = play([20.0, 22.0, 25.0, 28.0, 60.0, 90.0], WORLD, 256 + 60, 200.0);
        assert!(level >= 2 && rate > 26.0, "{level} {rate}");
        let (level, rate) = play([10.0; 6], WORLD, 256 + 60, 60.0);
        assert!(level == 5 && rate > 55.0, "{level} {rate}");
    }

    #[test]
    fn heat_takes_detail_and_gives_it_back() {
        let mut pace = Pace::new(Some(5), 0.0);
        (pace.screen, pace.heat) = (120.0, 3);
        assert_eq!(pace.most(256), 30.0);
        pace.begin(0.0, WORLD, 256);
        assert_eq!(pace.level, 3);
        pace.heat = 0;
        assert_eq!((pace.most(256), pace.most(256 + 60), pace.best()), (120.0, 60.0, 5));
    }

    #[test]
    fn nobody_plays() {
        let mut pace = Pace::new(None, 0.0);
        pace.begin(70_000.0, WORLD, 256 + 30);
        assert!(pace.left(70_000.0, WORLD, 256 + 30) > 60.0);
        assert!(pace.left(70_000.0, WORLD | SEAT, 256 + 30) < 40.0);
    }
}
