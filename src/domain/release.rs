use std::fmt;

pub const BUILD_NAME: &str = env!("BUILD_NAME");

const VERSION_KEY: &str = "version";
const URL_KEY: &str = "url";
const SIGNATURE_KEY: &str = "release_signature";
const KEY_SEPARATOR: char = '=';
const HEX_RADIX: u32 = 16;
const HEX_DIGITS_PER_BYTE: usize = 2;
const PACKED_PART_BITS: u32 = 21;
const PACKED_PART_MAX: u32 = (1 << PACKED_PART_BITS) - 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    pub fn parse(text: &str) -> Option<Version> {
        let mut parts = text.trim().split('.').map(|part| part.parse().ok());
        let numbers = [parts.next()??, parts.next()??, parts.next()??];

        parts.next().is_none().then_some(Version(numbers))
    }

    pub fn of_this_build() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_default()
    }

    pub fn packed(self) -> u64 {
        self.0.iter().fold(0, |packed, part| (packed << PACKED_PART_BITS) | u64::from((*part).min(PACKED_PART_MAX)))
    }

    pub fn from_packed(packed: u64) -> Option<Version> {
        let part = |place: u32| (packed >> (place * PACKED_PART_BITS)) as u32 & PACKED_PART_MAX;

        (packed != 0).then(|| Version([part(2), part(1), part(0)]))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let [major, minor, patch] = self.0;

        write!(formatter, "{major}.{minor}.{patch}")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateStatus {
    #[default]
    Unknown,
    Checking,
    Current,
    Available(Version),
    Unreachable,
}

impl UpdateStatus {
    pub fn after_a_failed_check(known: Option<&Release>) -> UpdateStatus {
        known.map_or(UpdateStatus::Unreachable, |release| UpdateStatus::Available(release.version))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    Offer,
    Wait,
    Install,
}

const ARRIVALS: [[Arrival; 2]; 2] = [[Arrival::Offer, Arrival::Offer], [Arrival::Wait, Arrival::Install]];

impl Arrival {
    pub fn of(installs_by_itself: bool, is_idle: bool) -> Arrival {
        ARRIVALS[usize::from(installs_by_itself)][usize::from(is_idle)]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OlderCopy {
    pub path: String,
    pub version: Option<Version>,
    pub updates_itself: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub url: String,
    pub signature: Vec<u8>,
}

impl Release {
    pub fn parse(manifest: &str) -> Option<Release> {
        Some(Release {
            version: Version::parse(value_of(manifest, VERSION_KEY)?)?,
            url: value_of(manifest, URL_KEY)?.into(),
            signature: bytes_of_hex(value_of(manifest, SIGNATURE_KEY)?)?,
        })
    }

    pub fn manifest(&self) -> String {
        let signature: String = self.signature.iter().map(|byte| format!("{byte:02x}")).collect();
        let lines = [(VERSION_KEY, self.version.to_string()), (URL_KEY, self.url.clone()), (SIGNATURE_KEY, signature)];

        lines.map(|(key, value)| format!("{key}{KEY_SEPARATOR}{value}\n")).concat()
    }

    pub fn signed_content(&self, executable: &[u8]) -> Vec<u8> {
        [format!("{VERSION_KEY}{KEY_SEPARATOR}{}\n", self.version).as_bytes(), executable].concat()
    }
}

fn value_of<'a>(manifest: &'a str, key: &str) -> Option<&'a str> {
    let values = manifest.lines().filter_map(|line| line.trim().split_once(KEY_SEPARATOR));

    values.filter(|(name, _)| *name == key).map(|(_, value)| value).next()
}

fn bytes_of_hex(text: &str) -> Option<Vec<u8>> {
    let starts = (0..text.len()).step_by(HEX_DIGITS_PER_BYTE);

    starts.map(|at| u8::from_str_radix(text.get(at..at + HEX_DIGITS_PER_BYTE)?, HEX_RADIX).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str =
        "version=0.7.0\nurl=https://example.com/capta/0.7.0/capta.exe\nsignature=11\nrelease_signature=00ff7a\n";

    #[test]
    fn an_update_installs_by_itself_only_when_asked_to_and_waits_while_capta_is_in_use() {
        assert_eq!(Arrival::of(false, true), Arrival::Offer);
        assert_eq!(Arrival::of(false, false), Arrival::Offer);
        assert_eq!(Arrival::of(true, false), Arrival::Wait);
        assert_eq!(Arrival::of(true, true), Arrival::Install);
    }

    #[test]
    fn a_version_survives_being_packed_into_a_window_answer_and_no_answer_is_no_version() {
        let versions = ["0.10.2", "1.0.0", "12.345.6789"].map(|text| Version::parse(text).unwrap());
        let packed = versions.map(Version::packed);

        assert_eq!(packed.map(Version::from_packed), versions.map(Some));
        assert!(packed[0] < packed[1] && packed[1] < packed[2]);
        assert_eq!(Version::from_packed(0), None);
    }

    #[test]
    fn versions_compare_by_number_not_by_text() {
        assert!(Version::parse("0.10.0") > Version::parse("0.9.1"));
        assert!(Version::parse("1.0.0") > Version::parse("0.99.99"));
        assert_eq!(Version::parse("0.7.0"), Version::parse(" 0.7.0\r"));
    }

    #[test]
    fn a_version_has_exactly_three_numbers() {
        assert_eq!(Version::parse("0.7"), None);
        assert_eq!(Version::parse("0.7.0.1"), None);
        assert_eq!(Version::parse("0.7.x"), None);
        assert_eq!(Version::parse(""), None);
    }

    #[test]
    fn a_version_shows_as_it_is_written() {
        assert_eq!(Version::parse("0.10.2").unwrap().to_string(), "0.10.2");
    }

    #[test]
    fn this_build_knows_its_own_version() {
        assert_eq!(Version::of_this_build().to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn the_manifest_names_the_version_the_file_and_its_signature() {
        let release = Release::parse(MANIFEST).unwrap();

        assert_eq!(release.version, Version::parse("0.7.0").unwrap());
        assert_eq!(release.url, "https://example.com/capta/0.7.0/capta.exe");
        assert_eq!(release.signature, [0x00, 0xff, 0x7a]);
    }

    #[test]
    fn a_manifest_signed_only_the_old_way_is_refused() {
        assert_eq!(Release::parse("version=0.7.0\nurl=https://example.com/capta.exe\nsignature=00ff7a\n"), None);
    }

    #[test]
    fn a_failed_check_keeps_the_version_already_found() {
        let known = Release::parse(MANIFEST);

        assert_eq!(UpdateStatus::after_a_failed_check(None), UpdateStatus::Unreachable);
        assert_eq!(
            UpdateStatus::after_a_failed_check(known.as_ref()),
            UpdateStatus::Available(Version::parse("0.7.0").unwrap())
        );
    }

    #[test]
    fn a_release_written_as_a_manifest_reads_back_the_same() {
        let release = Release {
            url: "C:\\Meus apps\\a=b\\capta (1).exe".into(),
            ..Release::parse(MANIFEST).unwrap()
        };

        assert_eq!(Release::parse(&release.manifest()), Some(release));
    }

    #[test]
    fn the_signed_content_starts_with_the_version_line() {
        let release = Release::parse(MANIFEST).unwrap();

        assert_eq!(release.signed_content(b"MZ"), b"version=0.7.0\nMZ");
    }

    #[test]
    fn a_manifest_with_windows_line_endings_reads_the_same() {
        assert_eq!(Release::parse(&MANIFEST.replace('\n', "\r\n")), Release::parse(MANIFEST));
    }

    #[test]
    fn a_manifest_missing_a_line_or_with_a_broken_signature_is_refused() {
        assert_eq!(Release::parse("version=0.7.0\nurl=https://example.com/capta.exe\n"), None);
        assert_eq!(Release::parse(&MANIFEST.replace("00ff7a", "00ff7")), None);
        assert_eq!(Release::parse(&MANIFEST.replace("00ff7a", "00fg7a")), None);
        assert_eq!(Release::parse("<html>Not found</html>"), None);
    }
}
