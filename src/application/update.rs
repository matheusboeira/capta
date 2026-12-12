use super::ports::{ExecutableSwap, ReleaseFeed, SignatureCheck};
use crate::domain::release::{Release, Version};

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

    pub fn newer(&self) -> Option<Release> {
        let release = Release::parse(&self.feed.manifest()?)?;

        (release.version > self.current).then_some(release)
    }

    pub fn install(&self, release: &Release) -> Result<(), UpdateFailure> {
        let executable = self.feed.download(&release.url).ok_or(UpdateFailure::Download)?;

        if !self.signature.is_authentic(&executable, &release.signature) {
            return Err(UpdateFailure::Signature);
        }

        self.swap.replace_and_restart(&executable).then_some(()).ok_or(UpdateFailure::Replacement)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    const AUTHENTIC: &[u8] = b"signed";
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
        fn is_authentic(&self, _content: &[u8], signature: &[u8]) -> bool {
            signature == AUTHENTIC
        }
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

        format!("version={version}\nurl=https://example.com/capta.exe\nsignature={hex}\n")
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

    #[test]
    fn only_a_newer_version_is_offered() {
        assert_eq!(updates(published("0.7.1", AUTHENTIC), true).0.newer().unwrap().version.to_string(), "0.7.1");
        assert_eq!(updates(published("0.7.0", AUTHENTIC), true).0.newer(), None);
        assert_eq!(updates(published("0.6.9", AUTHENTIC), true).0.newer(), None);
    }

    #[test]
    fn an_unreachable_or_broken_manifest_offers_nothing() {
        let unreachable = FixedFeed { manifest: None, executable: None };
        let broken = FixedFeed { manifest: Some("<html>".into()), executable: None };

        assert_eq!(updates(unreachable, true).0.newer(), None);
        assert_eq!(updates(broken, true).0.newer(), None);
    }

    #[test]
    fn an_authentic_download_replaces_the_executable() {
        let (updates, swapped) = updates(published("0.8.0", AUTHENTIC), true);
        let release = updates.newer().unwrap();

        assert_eq!(updates.install(&release), Ok(()));
        assert_eq!(*swapped.lock().unwrap(), [EXECUTABLE.to_vec()]);
    }

    #[test]
    fn a_download_with_the_wrong_signature_never_reaches_the_executable() {
        let (updates, swapped) = updates(published("0.8.0", b"forged"), true);
        let release = updates.newer().unwrap();

        assert_eq!(updates.install(&release), Err(UpdateFailure::Signature));
        assert!(swapped.lock().unwrap().is_empty());
    }

    #[test]
    fn a_failed_download_or_swap_is_reported() {
        let feed = FixedFeed {
            manifest: Some(manifest("0.8.0", AUTHENTIC)),
            executable: None,
        };
        let (offline, _) = updates(feed, true);
        let (locked, _) = updates(published("0.8.0", AUTHENTIC), false);

        assert_eq!(offline.install(&offline.newer().unwrap()), Err(UpdateFailure::Download));
        assert_eq!(locked.install(&locked.newer().unwrap()), Err(UpdateFailure::Replacement));
    }
}
