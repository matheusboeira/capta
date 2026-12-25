use super::ports::{ExecutableSwap, ReleaseFeed, SignatureCheck, UpdateMemory};
use crate::domain::release::{Release, Version};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    Current,
    Newer(Release),
    Unreachable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateFailure {
    Download,
    Signature,
    Replacement,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Installation {
    #[default]
    Idle,
    Downloading(Version),
    Waiting(Version),
    Failed(UpdateFailure),
}

pub struct Updates {
    feed: Box<dyn ReleaseFeed>,
    signature: Box<dyn SignatureCheck>,
    swap: Box<dyn ExecutableSwap>,
    memory: Box<dyn UpdateMemory>,
    current: Version,
}

impl Updates {
    pub fn new(
        feed: Box<dyn ReleaseFeed>,
        signature: Box<dyn SignatureCheck>,
        swap: Box<dyn ExecutableSwap>,
        memory: Box<dyn UpdateMemory>,
        current: Version,
    ) -> Updates {
        Updates { feed, signature, swap, memory, current }
    }

    pub fn check(&self) -> Lookup {
        let Some(release) = self.feed.manifest().as_deref().and_then(Release::parse) else {
            return Lookup::Unreachable;
        };

        match release.version > self.current {
            true => Lookup::Newer(release),
            false => Lookup::Current,
        }
    }

    pub fn install(&self, release: &Release) -> Result<(), UpdateFailure> {
        self.replace_with(release)?;
        self.memory.remember_update(release);

        Ok(())
    }

    pub fn restart(&self) -> bool {
        self.swap.restart()
    }

    pub fn catch_up(&self) -> bool {
        match self.check() {
            Lookup::Newer(release) => self.replace_with(&release).is_ok() && self.restart(),
            Lookup::Current | Lookup::Unreachable => false,
        }
    }

    fn replace_with(&self, release: &Release) -> Result<(), UpdateFailure> {
        let executable = self.feed.download(&release.url).ok_or(UpdateFailure::Download)?;

        if !self.signature.is_authentic(&release.signed_content(&executable), &release.signature) {
            return Err(UpdateFailure::Signature);
        }

        self.swap.replace(&executable).then_some(()).ok_or(UpdateFailure::Replacement)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    const EXECUTABLE: &[u8] = b"capta.exe";
    const RESTARTED: &[u8] = b"restarted";

    struct FixedFeed {
        manifest: Option<String>,
        executable: Option<Vec<u8>>,
    }

    impl ReleaseFeed for FixedFeed {
        fn manifest(&self) -> Option<String> {
            self.manifest.clone()
        }

        fn download(&self, _url: &str) -> Option<Vec<u8>> {
            self.executable.clone()
        }
    }

    struct KnownSignature;

    impl SignatureCheck for KnownSignature {
        fn is_authentic(&self, content: &[u8], signature: &[u8]) -> bool {
            signature == content
        }
    }

    fn signed_for(version: &str) -> Vec<u8> {
        [format!("version={version}\n").as_bytes(), EXECUTABLE].concat()
    }

    type Recorded<T> = Arc<Mutex<Vec<T>>>;

    struct RecordingSwap {
        swapped: Recorded<Vec<u8>>,
        succeeds: bool,
    }

    impl ExecutableSwap for RecordingSwap {
        fn replace(&self, executable: &[u8]) -> bool {
            self.swapped.lock().unwrap().push(executable.to_vec());

            self.succeeds
        }

        fn restart(&self) -> bool {
            self.swapped.lock().unwrap().push(RESTARTED.to_vec());

            self.succeeds
        }
    }

    #[derive(Clone, Default)]
    struct RecordingMemory(Recorded<Version>);

    impl UpdateMemory for RecordingMemory {
        fn remember_update(&self, release: &Release) {
            self.0.lock().unwrap().push(release.version);
        }
    }

    fn manifest(version: &str, signature: &[u8]) -> String {
        let hex: String = signature.iter().map(|byte| format!("{byte:02x}")).collect();

        format!("version={version}\nurl=https://example.com/capta.exe\nrelease_signature={hex}\n")
    }

    fn updates(feed: FixedFeed, succeeds: bool) -> (Updates, Recorded<Vec<u8>>) {
        let (updates, swapped, _) = remembering_updates(feed, succeeds);

        (updates, swapped)
    }

    fn remembering_updates(feed: FixedFeed, succeeds: bool) -> (Updates, Recorded<Vec<u8>>, Recorded<Version>) {
        let swapped = Arc::new(Mutex::new(Vec::new()));
        let swap = RecordingSwap { swapped: swapped.clone(), succeeds };
        let memory = RecordingMemory::default();
        let remembered = memory.0.clone();
        let current = Version::parse("0.7.0").unwrap();
        let updates = Updates::new(Box::new(feed), Box::new(KnownSignature), Box::new(swap), Box::new(memory), current);

        (updates, swapped, remembered)
    }

    fn published(version: &str, signature: &[u8]) -> FixedFeed {
        FixedFeed {
            manifest: Some(manifest(version, signature)),
            executable: Some(EXECUTABLE.to_vec()),
        }
    }

    fn newer(updates: &Updates) -> Release {
        let Lookup::Newer(release) = updates.check() else {
            panic!("no newer release");
        };

        release
    }

    #[test]
    fn only_a_newer_version_is_offered() {
        assert_eq!(newer(&updates(published("0.7.1", b"any"), true).0).version.to_string(), "0.7.1");
        assert_eq!(updates(published("0.7.0", b"any"), true).0.check(), Lookup::Current);
        assert_eq!(updates(published("0.6.9", b"any"), true).0.check(), Lookup::Current);
    }

    #[test]
    fn an_unreachable_or_broken_manifest_is_told_apart_from_being_current() {
        let unreachable = FixedFeed { manifest: None, executable: None };
        let broken = FixedFeed { manifest: Some("<html>".into()), executable: None };

        assert_eq!(updates(unreachable, true).0.check(), Lookup::Unreachable);
        assert_eq!(updates(broken, true).0.check(), Lookup::Unreachable);
    }

    #[test]
    fn an_authentic_download_replaces_the_executable_and_waits_to_be_told_to_restart() {
        let (updates, swapped) = updates(published("0.8.0", &signed_for("0.8.0")), true);
        let release = newer(&updates);

        assert_eq!(updates.install(&release), Ok(()));
        assert_eq!(*swapped.lock().unwrap(), [EXECUTABLE.to_vec()]);
        assert!(updates.restart());
        assert_eq!(*swapped.lock().unwrap(), [EXECUTABLE.to_vec(), RESTARTED.to_vec()]);
    }

    #[test]
    fn a_download_with_the_wrong_signature_never_reaches_the_executable() {
        let (updates, swapped) = updates(published("0.8.0", b"forged"), true);
        let release = newer(&updates);

        assert_eq!(updates.install(&release), Err(UpdateFailure::Signature));
        assert!(swapped.lock().unwrap().is_empty());
    }

    #[test]
    fn an_older_signed_build_announced_as_a_newer_version_is_refused() {
        let (updates, swapped) = updates(published("9.9.9", &signed_for("0.8.0")), true);
        let release = newer(&updates);

        assert_eq!(updates.install(&release), Err(UpdateFailure::Signature));
        assert!(swapped.lock().unwrap().is_empty());
    }

    #[test]
    fn only_an_update_that_went_in_is_remembered() {
        let (updates, _, remembered) = remembering_updates(published("0.8.0", &signed_for("0.8.0")), true);
        let (locked, _, forgotten) = remembering_updates(published("0.8.0", &signed_for("0.8.0")), false);
        let release = newer(&updates);

        assert!(updates.install(&release).is_ok() && locked.install(&release).is_err());
        assert_eq!(*remembered.lock().unwrap(), [release.version]);
        assert!(forgotten.lock().unwrap().is_empty());
    }

    #[test]
    fn an_older_copy_catches_up_with_the_last_update_only_when_it_is_newer_and_authentic() {
        let (older, swapped) = updates(published("0.8.0", &signed_for("0.8.0")), true);
        let (current, untouched) = updates(published("0.7.0", &signed_for("0.7.0")), true);
        let (forged, refused) = updates(published("0.8.0", b"forged"), true);
        let (missing, _) = updates(FixedFeed { manifest: None, executable: None }, true);

        assert!(older.catch_up());
        assert!(!current.catch_up() && !forged.catch_up() && !missing.catch_up());
        assert_eq!(*swapped.lock().unwrap(), [EXECUTABLE.to_vec(), RESTARTED.to_vec()]);
        assert!(untouched.lock().unwrap().is_empty() && refused.lock().unwrap().is_empty());
    }

    #[test]
    fn a_failed_download_or_swap_is_reported() {
        let feed = FixedFeed {
            manifest: Some(manifest("0.8.0", &signed_for("0.8.0"))),
            executable: None,
        };
        let (offline, _) = updates(feed, true);
        let (locked, _) = updates(published("0.8.0", &signed_for("0.8.0")), false);

        assert_eq!(offline.install(&newer(&offline)), Err(UpdateFailure::Download));
        assert_eq!(locked.install(&newer(&locked)), Err(UpdateFailure::Replacement));
    }
}
