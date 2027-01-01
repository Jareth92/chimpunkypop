//! One local profile per Windows user. No window handles or input history.
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MAX_FILE_BYTES: u64 = 4096;
const FILENAME: &str = "profile.txt";
pub const MAX_CHARS: usize = 24;

pub fn valid_label(s: &str) -> bool {
    !s.is_empty()
        && s == s.trim()
        && s.chars().count() <= MAX_CHARS
        && !s.chars().any(char::is_control)
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub personality: String,
    born: u64,
    together_ms: u64,
    sessions: u64,
    bananas: u64,
    last_banana: u64,
    pub paused: bool,
    pub napping: bool,
}

impl Profile {
    fn new(now: u64) -> Self {
        Self {
            name: "Chimpunky".into(),
            personality: "Curioso".into(),
            born: now,
            together_ms: 0,
            sessions: 0,
            bananas: 0,
            last_banana: 0,
            paused: false,
            napping: false,
        }
    }

    pub fn feed(&mut self) {
        self.bananas = self.bananas.saturating_add(1);
        self.last_banana = unix_seconds();
    }

    fn stats(&self, now: u64, sleeping: bool) -> String {
        let mood = if sleeping {
            "Dormido"
        } else if self.bananas > 0
            && (self.last_banana..self.last_banana.saturating_add(300)).contains(&now)
        {
            "Contento"
        } else {
            "Tranquilo"
        };
        let age = now.saturating_sub(self.born);
        let elapsed = self.together_ms / 1000;
        // The first XP source is feeding. Derive level instead of persisting a second counter.
        let xp = self.bananas;
        format!(
            "Nivel {}    ·    {xp} XP    ·    {mood}\r\n\
             Plátanos comidos    {}\r\n\
             Edad    {} d  {} h  {} min\r\n\
             Tiempo contigo    {} h  {:02} min  {:02} s\r\n\
             Sesiones    {}",
            1 + xp / 10,
            self.bananas,
            age / 86400,
            age / 3600 % 24,
            age / 60 % 60,
            elapsed / 3600,
            elapsed / 60 % 60,
            elapsed % 60,
            self.sessions,
        )
    }

    fn encode(&self) -> io::Result<String> {
        if !valid_label(&self.name) || !valid_label(&self.personality) {
            return Err(invalid());
        }
        Ok(format!(
            "version=1\nname={}\npersonality={}\nborn_unix={}\ntogether_ms={}\nsessions={}\n\
             bananas={}\nlast_banana_unix={}\nwalking_paused={}\nmanual_nap={}\n",
            self.name,
            self.personality,
            self.born,
            self.together_ms,
            self.sessions,
            self.bananas,
            self.last_banana,
            self.paused,
            self.napping,
        ))
    }

    fn decode(text: &str) -> io::Result<Self> {
        let mut fields = BTreeMap::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let (key, value) = line.split_once('=').ok_or_else(invalid)?;
            if fields.insert(key, value).is_some() {
                return Err(invalid());
            }
        }
        let mut get = |key: &str| fields.remove(key).ok_or_else(invalid);
        if get("version")? != "1" {
            return Err(invalid());
        }
        let pet = Self {
            name: get("name")?.into(),
            personality: get("personality")?.into(),
            born: get("born_unix")?.parse().map_err(|_| invalid())?,
            together_ms: get("together_ms")?.parse().map_err(|_| invalid())?,
            sessions: get("sessions")?.parse().map_err(|_| invalid())?,
            bananas: get("bananas")?.parse().map_err(|_| invalid())?,
            last_banana: get("last_banana_unix")?.parse().map_err(|_| invalid())?,
            paused: get("walking_paused")?.parse().map_err(|_| invalid())?,
            napping: get("manual_nap")?.parse().map_err(|_| invalid())?,
        };
        if !fields.is_empty() || !valid_label(&pet.name) || !valid_label(&pet.personality) {
            return Err(invalid());
        }
        Ok(pet)
    }
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Perfil incompleto o de otra versión. Se conservó el archivo original.",
    )
}

fn read_profile(path: &Path) -> io::Result<Option<Profile>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut text = String::new();
    file.take(MAX_FILE_BYTES + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(invalid());
    }
    Profile::decode(&text).map(Some)
}

// Under the per-profile lock, only an interrupted save can leave this staging file.
fn replace(path: &Path, contents: &str) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    if let Err(e) = fs::remove_file(&tmp)
        && e.kind() != io::ErrorKind::NotFound
    {
        return Err(e);
    }
    let mut file = File::create_new(&tmp)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(tmp, path)
}

pub struct Memory {
    pub pet: Profile,
    path: PathBuf,
    started: Instant,
    _lock: File,
}

impl Memory {
    pub fn open() -> io::Result<Self> {
        let base = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or_else(|| io::Error::other("Falta LOCALAPPDATA."))?;
        Self::open_in(&base.join("ChimpunkyPop"), unix_seconds())
    }

    fn open_in(dir: &Path, now: u64) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("profile.lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "ChimpunkyPop ya está usando este perfil.",
                ));
            }
            Err(fs::TryLockError::Error(e)) => return Err(e),
        }
        let path = dir.join(FILENAME);
        let backup = path.with_extension("bak");
        let mut pet = match read_profile(&path)? {
            Some(pet) => {
                // Keep the last validated session even after many subsequent autosaves.
                replace(&backup, &pet.encode()?)?;
                pet
            }
            // Only a missing primary allows recovery. Leave the backup intact for retries.
            None => read_profile(&backup)
                .map_err(|e| {
                    io::Error::new(
                        e.kind(),
                        format!("Falta profile.txt y no se pudo leer profile.bak. {e}"),
                    )
                })?
                .unwrap_or_else(|| Profile::new(now)),
        };
        pet.sessions = pet.sessions.saturating_add(1);
        let memory = Self {
            pet,
            path,
            started: Instant::now(),
            _lock: lock,
        };
        memory.save()?;
        Ok(memory)
    }

    // Always start from the previous session's total. Repeated saves never double-count.
    fn snapshot(&self, elapsed: Duration) -> Profile {
        let mut pet = self.pet.clone();
        pet.together_ms = pet
            .together_ms
            .saturating_add(u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX));
        pet
    }

    pub fn stats(&self, sleeping: bool) -> String {
        self.snapshot(self.started.elapsed())
            .stats(unix_seconds(), sleeping)
    }

    pub fn save(&self) -> io::Result<()> {
        let snapshot = self.snapshot(self.started.elapsed());
        replace(&self.path, &snapshot.encode()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    // Each test works in its own newly created folder, never the player's actual profile.
    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let path = env::temp_dir().join(format!(
                "chimpunkypop-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn start(&self, now: u64) -> Memory {
            Memory::open_in(&self.0, now).unwrap()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn first_launch_saves_a_profile_immediately() {
        let dir = Scratch::new();
        let m = dir.start(100);
        let pet = read_profile(&m.path).unwrap().unwrap();
        assert_eq!(pet.sessions, 1);
        assert_eq!(pet.born, 100);
        assert_eq!(pet.name, "Chimpunky");
        assert!(!pet.paused && !pet.napping);
        assert!(m.stats(false).contains("Nivel 1"));
    }

    #[test]
    fn restart_keeps_identity_food_and_preferences() {
        let dir = Scratch::new();
        {
            let mut m = dir.start(10);
            m.pet.name = "Ñoño = 🐒".into();
            m.pet.personality = "Travieso".into();
            m.pet.feed();
            m.pet.paused = true;
            m.pet.napping = true;
            m.save().unwrap();
        }
        let m = dir.start(86410);
        assert_eq!(m.pet.name, "Ñoño = 🐒");
        assert_eq!(m.pet.personality, "Travieso");
        assert_eq!(m.pet.bananas, 1);
        assert!(m.pet.paused && m.pet.napping);
        assert_eq!(m.pet.born, 10);
        assert_eq!(m.pet.sessions, 2);
        assert!(m.pet.stats(86410, false).contains("Edad    1 d"));
    }

    #[test]
    fn elapsed_time_excludes_offline_time_and_never_counts_a_checkpoint_twice() {
        let dir = Scratch::new();
        let m = dir.start(10);
        for secs in [60, 120, 120] {
            let pet = m.snapshot(Duration::from_secs(secs));
            replace(&m.path, &pet.encode().unwrap()).unwrap();
        }
        drop(m);
        let m = dir.start(1_000_000);
        assert_eq!(m.pet.together_ms, 120_000);
        assert_eq!(m.snapshot(Duration::from_millis(1850)).together_ms, 121_850);
    }

    #[test]
    fn backup_is_the_previous_session_even_after_repeated_saves() {
        let dir = Scratch::new();
        let m = dir.start(100);
        let first = fs::read(&m.path).unwrap();
        drop(m);
        let mut m = dir.start(200);
        m.pet.feed();
        m.save().unwrap();
        m.save().unwrap();
        assert_eq!(fs::read(m.path.with_extension("bak")).unwrap(), first);
    }

    #[test]
    fn recovery_restores_the_previous_session_when_the_profile_disappears() {
        let dir = Scratch::new();
        let path = dir.0.join(FILENAME);
        let backup = path.with_extension("bak");
        {
            let mut first = dir.start(10);
            first.pet.name = "Mono 🐒".into();
            first.pet.personality = "Travieso".into();
            first.pet.feed();
            first.pet.paused = true;
            first.pet.napping = true;
            first.save().unwrap();
        }
        let original = fs::read(&path).unwrap();
        let mut expected = read_profile(&path).unwrap().unwrap();
        expected.sessions += 1;
        // The next launch creates the backup. Later changes only reach the primary.
        {
            let mut second = dir.start(20);
            second.pet.feed();
            second.save().unwrap();
        }
        fs::remove_file(&path).unwrap();
        {
            let restored = dir.start(30);
            assert_eq!(restored.pet, expected);
            let saved = read_profile(&path).unwrap().unwrap();
            assert!(saved.together_ms >= expected.together_ms);
            expected.together_ms = saved.together_ms;
            assert_eq!(saved, expected);
            assert_eq!(fs::read(&backup).unwrap(), original);
        }
        // A normal restart must prefer the newly saved primary over the older backup.
        expected.sessions += 1;
        assert_eq!(dir.start(40).pet, expected);
    }

    #[test]
    fn recovery_rejects_a_bad_backup_without_creating_a_fresh_profile() {
        let dir = Scratch::new();
        let path = dir.0.join(FILENAME);
        let backup = path.with_extension("bak");
        let valid = Profile::new(10).encode().unwrap();
        for bad in [
            Vec::new(),
            valid.replace("version=1", "version=2").into_bytes(),
            vec![0xff],
            vec![b'x'; 4097],
        ] {
            fs::write(&backup, &bad).unwrap();
            let error = Memory::open_in(&dir.0, 20).err().unwrap();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            assert!(error.to_string().contains("profile.bak"));
            assert!(!path.try_exists().unwrap());
            assert_eq!(fs::read(&backup).unwrap(), bad);
        }
    }

    #[test]
    fn recovery_leaves_an_invalid_primary_and_valid_backup_untouched() {
        let dir = Scratch::new();
        let path = dir.0.join(FILENAME);
        let backup = path.with_extension("bak");
        let valid = Profile::new(10).encode().unwrap();
        fs::write(&backup, &valid).unwrap();
        fs::write(&path, b"incomplete").unwrap();
        assert!(Memory::open_in(&dir.0, 20).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"incomplete");
        assert_eq!(fs::read_to_string(&backup).unwrap(), valid);
    }

    #[test]
    fn recovery_can_retry_after_the_first_write_fails() {
        let dir = Scratch::new();
        let path = dir.0.join(FILENAME);
        let backup = path.with_extension("bak");
        let tmp = path.with_extension("tmp");
        let mut pet = Profile::new(10);
        pet.sessions = 7;
        let original = pet.encode().unwrap();
        fs::write(&backup, &original).unwrap();
        fs::create_dir(&tmp).unwrap();
        assert!(Memory::open_in(&dir.0, 20).is_err());
        assert!(!path.try_exists().unwrap());
        assert_eq!(fs::read_to_string(&backup).unwrap(), original);
        fs::remove_dir(&tmp).unwrap();
        pet.sessions += 1;
        assert_eq!(dir.start(30).pet, pet);
        assert_eq!(fs::read_to_string(&backup).unwrap(), original);
    }

    #[test]
    fn second_instance_cannot_write_or_increment_sessions() {
        let dir = Scratch::new();
        let m = dir.start(1);
        assert_eq!(
            Memory::open_in(&dir.0, 2).err().unwrap().kind(),
            io::ErrorKind::WouldBlock
        );
        assert_eq!(read_profile(&m.path).unwrap().unwrap().sessions, 1);
        drop(m);
        assert_eq!(dir.start(3).pet.sessions, 2);
    }

    #[test]
    fn bad_or_future_profile_is_preserved_along_with_backup() {
        let dir = Scratch::new();
        let path = dir.0.join(FILENAME);
        let backup = path.with_extension("bak");
        fs::write(&backup, b"last good save").unwrap();
        let valid = Profile::new(10).encode().unwrap();
        for bad in [
            String::new(),
            valid.replace("version=1", "version=2"),
            valid.replace("sessions=0", "sessions=-1"),
            valid.replace("manual_nap=false\n", ""),
            valid.replace("walking_paused=false", "walking_paused=maybe"),
            format!("{valid}name=Duplicado\n"),
            format!("{valid}unknown=1\n"),
            "x".repeat(4097),
        ] {
            fs::write(&path, &bad).unwrap();
            assert!(Memory::open_in(&dir.0, 100).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), bad);
            assert_eq!(fs::read(&backup).unwrap(), b"last good save");
        }
    }

    #[test]
    fn failed_save_preserves_last_profile_and_can_be_retried() {
        let dir = Scratch::new();
        let mut m = dir.start(1);
        let tmp = m.path.with_extension("tmp");
        fs::create_dir(&tmp).unwrap();
        m.pet.feed();
        assert!(m.save().is_err());
        assert_eq!(read_profile(&m.path).unwrap().unwrap().bananas, 0);
        fs::remove_dir(&tmp).unwrap();
        fs::write(&tmp, b"incomplete").unwrap();
        m.save().unwrap();
        assert_eq!(read_profile(&m.path).unwrap().unwrap().bananas, 1);
        assert!(!tmp.exists());
    }

    #[test]
    fn accepts_utf8_bom_and_windows_line_endings() {
        let p = Profile::new(1);
        let text = p.encode().unwrap().replace('\n', "\r\n");
        assert_eq!(Profile::decode(&format!("\u{feff}{text}")).unwrap(), p);
    }

    #[test]
    fn names_have_length_limits_and_cannot_inject_fields() {
        assert!(valid_label(&"🐒".repeat(24)));
        assert!(!valid_label(&"n".repeat(25)));
        for name in ["", "  ", "a\0b", "Mono\nbananas=10", "a\rb", " test"] {
            assert!(!valid_label(name));
        }
    }

    #[test]
    fn level_mood_and_sleep_are_derived_at_display_time() {
        let mut pet = Profile::new(10);
        pet.bananas = 9;
        assert!(pet.stats(400, false).contains("Nivel 1"));
        pet.feed();
        let fed = pet.last_banana;
        let stats = pet.stats(fed, false);
        assert!(stats.contains("Nivel 2") && stats.contains("10 XP"));
        assert!(pet.stats(fed + 299, false).contains("Contento"));
        assert!(pet.stats(fed + 300, false).contains("Tranquilo"));
        assert!(pet.stats(fed, true).contains("Dormido"));
    }

    #[test]
    fn clock_reversal_and_large_counters_do_not_wrap() {
        let mut pet = Profile::new(100);
        pet.bananas = u64::MAX;
        pet.feed();
        assert_eq!(pet.bananas, u64::MAX);
        assert!(pet.stats(50, false).contains("Edad    0 d"));
    }
}
