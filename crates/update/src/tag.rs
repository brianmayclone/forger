//! Names of releases: `v0.5.13`, where the last number rises with every build.
//! Up to the twelfth build they were called `v0.5.0-build.12`, which is older.

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Tag([u32; 3], u32);

impl Tag {
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim().strip_prefix('v')?;
        let (version, build) = match text.split_once("-build.") {
            Some((version, build)) => (version, build.parse().ok()?),
            None => (text, u32::MAX),
        };
        let mut parts = version.split('.').map(|n| n.parse().ok());
        let tag = Self([parts.next()??, parts.next()??, parts.next()??], build);
        parts.next().is_none().then_some(tag)
    }
}

#[test]
fn newer_ones_are_larger() {
    let all = ["v0.5.0-build.8", "v0.5.0-build.10", "v0.5.0-build.12", "v0.5.13", "v0.5.14", "v0.5.100", "v0.6.101"].map(|t| Tag::read(t).unwrap());
    assert!(all.is_sorted_by(|a, b| a < b));
    for bad in ["", "0.5.0", "v0.5", "v0.5.0.1", "v0.5.0-build.", "v0.5.0-build.x", "v../../x"] {
        assert_eq!(Tag::read(bad), None, "{bad}");
    }
}
