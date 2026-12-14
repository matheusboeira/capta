use super::ports::{ExecutableSwap, ReleaseFeed, SignatureCheck};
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

pub struct Updates {
    feed: Box<dyn ReleaseFeed>,
    signature: Box<dyn SignatureCheck>,
    swap: Box<dyn ExecutableSwap>,
    current: Version,
}

impl Updates {
    pub fn new(
        feed: Box<dyn ReleaseFeed>,
        signature: Box<dyn SignatureCheck>,
        swap: Box<dyn ExecutableSwap>,
        current: Version,
    ) -> Updates {
        Updates { feed, signature, swap, current }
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
        let executable = self.feed.download(&release.url).ok_or(UpdateFailure::Download)?;

        if !self.signature.is_authentic(&release.signed_content(&executable), &release.signature) {
            return Err(UpdateFailure::Signature);
        }

        self.swap.replace_and_restart(&executable).then_some(()).ok_or(UpdateFailure::Replacement)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    const EXECUTABLE: &[u8] = b"capta.exe";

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

    struct RecordingSwap {
        swapped: Arc<Mutex<Vec<Vec<u8>>>>,
        succeeds: bool,
    }

    impl ExecutableSwap for RecordingSwap {
        fn replace_and_restart(&self, executable: &[u8]) -> bool {
            self.swapped.lock().unwrap().push(executable.to_vec());

            self.succeeds
        }
    }

    fn manifest(version: &str, signature: &[u8]) -> String {
        let hex: String = signature.iter().map(|byte| format!("{byte:02x}")).collect();

        format!("version={version}\nurl=https://example.com/capta.exe\nrelease_signature={hex}\n")
    }

    fn updates(feed: FixedFeed, succeeds: bool) -> (Updates, Arc<Mutex<Vec<Vec<u8>>>>) {
        let swapped = Arc::new(Mutex::new(Vec::new()));
        let swap = RecordingSwap { swapped: swapped.clone(), succeeds };
        let current = Version::parse("0.7.0").unwrap();

        (Updates::new(Box::new(feed), Box::new(KnownSignature), Box::new(swap), current), swapped)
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
    fn an_authentic_download_replaces_the_executable() {
        let (updates, swapped) = updates(published("0.8.0", &signed_for("0.8.0")), true);
        let release = newer(&updates);

        assert_eq!(updates.install(&release), Ok(()));
        assert_eq!(*swapped.lock().unwrap(), [EXECUTABLE.to_vec()]);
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
