use super::*;

#[test]
fn slow_download_cannot_replace_a_newer_one() -> io::Result<()> {
    let place = Place(std::env::temp_dir().join(format!("forger-order-{}", std::process::id())));
    fs::create_dir(&place.0)?;
    let incoming = place.0.join("incoming");
    for version in ["v3.0.0", "v2.0.0"] {
        fs::create_dir(&incoming)?;
        place.keep(&incoming, version)?;
    }
    assert_eq!(place.waiting(), Tag::read("v3.0.0"));
    fs::remove_dir_all(place.0)
}

#[test]
fn an_open_game_retains_its_files() -> io::Result<()> {
    let place = Place(std::env::temp_dir().join(format!("forger-locked-{}", std::process::id())));
    let current = place.0.join("current");
    fs::create_dir_all(&current)?;
    fs::write(current.join(NAME), "v2.0.0")?;
    let running = place.lock()?;
    running.lock_shared()?;
    assert!(place.choose(Tag::read("v3.0.0").unwrap()).is_none());
    drop(running);
    assert!(current.join(NAME).is_file());
    fs::remove_dir_all(place.0)
}

#[test]
fn three_starts_without_a_sign_of_life_reject_the_version() -> io::Result<()> {
    let place = Place(std::env::temp_dir().join(format!("forger-tries-{}", std::process::id())));
    fs::create_dir(&place.0)?;
    let own = Tag::read("v1.0.0").unwrap();
    let incoming = place.0.join("incoming");
    let program = incoming.join(PROGRAM);
    fs::create_dir_all(program.parent().unwrap())?;
    fs::write(&program, b"test")?;
    place.keep(&incoming, "v2.0.0")?;
    let expected = place.0.join("current").join(PROGRAM);
    for attempt in 1..=3 {
        assert_eq!(place.choose(own).unwrap().program, expected);
        assert_eq!(place.tries(), attempt);
        assert_eq!(place.bad(), None);
    }
    assert!(place.choose(own).is_none());
    assert_eq!(place.bad(), Tag::read("v2.0.0"));
    assert_eq!(place.tries(), 0);
    assert!(!expected.try_exists()?);
    // Even a second copy of this version must not be selected.
    fs::create_dir_all(program.parent().unwrap())?;
    fs::write(&program, b"test")?;
    place.keep(&incoming, "v2.0.0")?;
    assert!(place.choose(own).is_none());
    assert_eq!(place.waiting(), place.bad());
    fs::remove_dir_all(place.0)
}

fn stage(place: &Place, version: &str) -> io::Result<()> {
    let next = place.0.join("next");
    let program = next.join(PROGRAM);
    fs::create_dir_all(program.parent().unwrap())?;
    fs::write(program, version)?;
    fs::write(next.join(NAME), version)
}

#[test]
fn selected_program_is_protected_until_launch() -> io::Result<()> {
    use std::sync::Barrier;

    let place = Place(std::env::temp_dir().join(format!("forger-selection-{}", std::process::id())));
    fs::create_dir(&place.0)?;
    let own = Tag::read("v1.0.0").unwrap();
    let newer = Tag::read("v3.0.0").unwrap();
    stage(&place, "v2.0.0")?;
    let selected = place.choose(own).unwrap();
    // Simulate a completed download between selection and starting the executable.
    stage(&place, "v3.0.0")?;
    let gate = Barrier::new(2);
    std::thread::scope(|scope| {
        let other = Place(place.0.clone());
        let peer = &gate;
        scope.spawn(move || {
            peer.wait();
            drop(other.choose(own));
            assert_eq!(other.current(), Tag::read("v2.0.0"));
            assert_eq!(other.waiting(), Some(newer));
            assert!(other.choose(newer).is_none());
            assert_eq!(other.current(), Tag::read("v2.0.0"));
        });
        gate.wait();
    });
    assert_eq!(fs::read_to_string(&selected.program)?, "v2.0.0");
    drop(selected);
    let activated = place.choose(own).unwrap();
    assert_eq!(fs::read_to_string(&activated.program)?, "v3.0.0");
    drop(activated);
    // A late child of the previous choice must never run with v3 assets.
    assert!(place.running(Tag::read("v2.0.0").unwrap()).is_none());
    let game = place.running(newer).unwrap();
    assert!(place.choose(newer).is_none());
    assert_eq!(place.current(), Some(newer));
    drop(game);
    assert!(place.choose(newer).is_none());
    assert!(!place.0.join("current").try_exists()?);
    fs::remove_dir_all(place.0)
}

#[test]
fn interrupted_upgrade_does_not_inherit_three_failed_starts() -> io::Result<()> {
    let place = Place(std::env::temp_dir().join(format!("forger-interrupt-{}", std::process::id())));
    fs::create_dir(&place.0)?;
    let own = Tag::read("v1.0.0").unwrap();
    stage(&place, "v2.0.0")?;
    for _ in 0..3 {
        drop(place.choose(own).unwrap());
    }
    assert_eq!(place.tries(), 3);
    let stale = fs::read(place.0.join("tries"))?;
    stage(&place, "v3.0.0")?;
    let current = place.0.join("current");
    fs::rename(&current, place.0.join("old"))?;
    fs::rename(place.0.join("next"), &current)?;
    // Stop before removing the previous version's counter.
    assert_eq!(fs::read(place.0.join("tries"))?, stale);
    let selected = place.choose(own).unwrap();
    assert_eq!(fs::read_to_string(&selected.program)?, "v3.0.0");
    assert_eq!(place.bad(), None);
    assert_eq!(place.tries(), 1);
    drop(selected);
    fs::remove_dir_all(place.0)
}

#[cfg(windows)]
#[test]
fn keep_and_advance_wait_for_windows_handles() -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;

    fn while_held(folder: &Path, action: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        // Share reads and writes, but not deletion. Hold the directory
        // itself too, since some file systems allow moving open children.
        let file = File::options().read(true).share_mode(3).open(folder.join(PROGRAM))?;
        let directory = File::options().read(true).share_mode(3)
            .custom_flags(0x0200_0000) // FILE_FLAG_BACKUP_SEMANTICS
            .open(folder)?;
        let blocked = fs::rename(folder, folder.with_extension("probe")).unwrap_err();
        assert!(busy(&blocked), "{blocked}");
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            drop((file, directory));
        });
        let result = action();
        release.join().unwrap();
        result
    }

    let place = Place(std::env::temp_dir().join(format!("forger-held-{}", std::process::id())));
    fs::create_dir(&place.0)?;
    let source = place.0.join("incoming");
    fs::create_dir(&source)?;
    fs::write(source.join(PROGRAM), b"new")?;
    while_held(&source, || place.keep(&source, "v2.0.0"))?;
    assert_eq!(place.waiting(), Tag::read("v2.0.0"));
    let current = place.0.join("current");
    fs::create_dir(&current)?;
    fs::write(current.join(PROGRAM), b"old")?;
    fs::write(current.join(NAME), "v1.1.0")?;
    while_held(&current, || place.advance(Tag::read("v1.0.0").unwrap()).map(drop))?;
    assert_eq!(place.current(), Tag::read("v2.0.0"));
    assert_eq!(fs::read(current.join(PROGRAM))?, b"new");
    assert_eq!(place.waiting(), None);
    fs::remove_dir_all(place.0)
}

#[test]
fn windows_errors_share_a_bounded_budget() {
    let mut waits = 1;
    let mut calls = 0;
    let mut attempt = || {
        calls += 1;
        if calls == 2 { Ok(()) } else { Err(io::Error::from_raw_os_error(32)) }
    };
    retry(&mut waits, &mut attempt, busy).unwrap();
    assert!(retry(&mut waits, &mut attempt, busy).is_err());
    assert_eq!(calls, 3);
    for code in [5, 33] {
        assert!(busy(&io::Error::from_raw_os_error(code)));
    }
    let mut waits = 9;
    let missing = || Err::<(), _>(io::Error::from_raw_os_error(2));
    assert!(retry(&mut waits, missing, busy).is_err());
    assert_eq!(waits, 9);
}

#[test]
fn failed_move_restores_the_previous_program() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("forger-move-{}", std::process::id()));
    fs::create_dir(&root)?;
    for (name, previous) in [("next", "next-old"), ("current", "old")] {
        let target = root.join(name);
        let backup = root.join(previous);
        let source = root.join("incoming");
        fs::create_dir(&target)?;
        fs::write(target.join(NAME), "v1.0.0")?;
        let mut waits = 0;
        // The second move fails with a missing source.
        assert!(replace(&source, &target, &backup, &mut waits).is_err());
        assert_eq!(fs::read_to_string(target.join(NAME))?, "v1.0.0");
        // Simulate an interruption before the rollback.
        fs::rename(&target, &backup)?;
        restore(&target, &backup, &mut waits)?;
        assert_eq!(fs::read_to_string(target.join(NAME))?, "v1.0.0");
        fs::create_dir(&source)?;
        fs::write(source.join(NAME), "v2.0.0")?;
        replace(&source, &target, &backup, &mut waits)?;
        assert_eq!(fs::read_to_string(target.join(NAME))?, "v2.0.0");
        assert!(!backup.try_exists()?);
    }
    fs::remove_dir_all(root)
}

#[test]
fn caught_panics_count_but_clean_short_sessions_reset_attempts() -> io::Result<()> {
    let place = Place(std::env::temp_dir().join(format!("forger-panic-{}", std::process::id())));
    fs::create_dir(&place.0)?;
    let own = Tag::read("v1.0.0").unwrap();
    let newer = Tag::read("v2.0.0").unwrap();
    stage(&place, "v2.0.0")?;
    let child = || Place(place.0.clone());
    let crash = || std::panic::catch_unwind(|| panic!("early exit")).is_ok();
    drop(place.choose(own).unwrap());
    assert!(!updated(child(), own, || panic!("wrong version must not run")));
    assert!(!updated(child(), newer, crash));
    assert_eq!(place.tries(), 1);
    drop(place.choose(own).unwrap());
    assert!(updated(child(), newer, || true));
    assert_eq!(place.tries(), 0);
    for attempt in 1..=3 {
        drop(place.choose(own).unwrap());
        assert!(!updated(child(), newer, crash));
        assert_eq!(place.tries(), attempt);
    }
    assert!(place.choose(own).is_none());
    assert_eq!(place.bad(), Some(newer));
    fs::remove_dir_all(place.0)
}
