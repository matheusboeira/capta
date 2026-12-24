use super::settings::Language;

pub const READER: usize = 0;

pub const READER_PARTS: &[ReaderPart] = &[
    ReaderPart {
        file: "capta-reader-1.exe",
        bytes: 9_554_432,
        sha256: "a35c9163f2b27c7e38f5e71a8f5aa5d0f8f94bb0810586219560d2d8be256e48",
        names: ["Leitura de texto melhor", "Better text reading"],
    },
    ReaderPart {
        file: "reader-chinese-japanese-1.pack",
        bytes: 10_130_423,
        sha256: "b46739e53dd8f758378b7b8ec6b3ec058f824e4e092183b9761fb5db6019f22d",
        names: ["Chinês e japonês", "Chinese and Japanese"],
    },
    ReaderPart {
        file: "reader-cyrillic-1.pack",
        bytes: 4_092_791,
        sha256: "b0606421c59f44f44a9c8b34ea785b1d213984bc05dfa6883a45810f238891af",
        names: ["Russo e outros cirílicos", "Russian and other Cyrillic"],
    },
    ReaderPart {
        file: "reader-korean-1.pack",
        bytes: 6_822_455,
        sha256: "7ae9e6abb35c28e564e2f088d78a4f1722f360b216deaa839029c38e3907af66",
        names: ["Coreano", "Korean"],
    },
    ReaderPart {
        file: "reader-greek-1.pack",
        bytes: 3_971_081,
        sha256: "73224d29ed4665e4d1f6ec144fdc366be0f6099b9d7a8da8f90907fb25f40561",
        names: ["Grego", "Greek"],
    },
    ReaderPart {
        file: "reader-thai-1.pack",
        bytes: 4_012_885,
        sha256: "b6e1fa7b6810e6cfcc2dae3de14c23a5f9e0f48be13f59b2545e8b497090368c",
        names: ["Tailandês", "Thai"],
    },
    ReaderPart {
        file: "reader-hindi-1.pack",
        bytes: 4_027_305,
        sha256: "afe5518ade1171c82c5ff0841b08fda66f9650bf251b4edc9639bc46219b027d",
        names: ["Hindi", "Hindi"],
    },
    ReaderPart {
        file: "reader-arabic-1.pack",
        bytes: 4_067_453,
        sha256: "ed78b4b301dab1a716917e7e2272fa1185b8120f0796f9228c26e216dcf70784",
        names: ["Árabe", "Arabic"],
    },
];

const BYTES_PER_MEGABYTE: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct ReaderPart {
    pub file: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    pub names: [&'static str; 2],
}

impl ReaderPart {
    pub fn name(&self, language: Language) -> &'static str {
        self.names[language as usize]
    }

    pub fn megabytes(&self) -> u64 {
        ((self.bytes + BYTES_PER_MEGABYTE / 2) / BYTES_PER_MEGABYTE).max(1)
    }

    pub fn percent_of(&self, received: u64) -> u8 {
        (received.min(self.bytes) * 100 / self.bytes.max(1)) as u8
    }

    pub fn has_digest(&self, digest: &[u8]) -> bool {
        let written: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();

        written.eq_ignore_ascii_case(self.sha256)
    }

    pub fn is_version_of_it(&self, file: &str) -> bool {
        family_of(file).is_some_and(|family| family_of(self.file) == Some(family))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartStatus {
    Missing,
    Downloading(u8),
    Installed,
    NotDownloaded,
    NotRemoved,
}

impl PartStatus {
    pub fn is_installed(self) -> bool {
        matches!(self, PartStatus::Installed | PartStatus::NotRemoved)
    }

    pub fn is_downloading(self) -> bool {
        matches!(self, PartStatus::Downloading(_))
    }
}

fn family_of(file: &str) -> Option<(&str, &str)> {
    let (name, extension) = file.rsplit_once('.')?;
    let (family, version) = name.rsplit_once('-')?;

    version.parse::<u32>().is_ok().then_some((family, extension))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST_LETTERS: usize = 64;

    fn part(bytes: u64) -> ReaderPart {
        ReaderPart { bytes, ..READER_PARTS[READER] }
    }

    #[test]
    fn every_part_has_a_file_with_a_version_a_size_and_a_whole_digest() {
        for (index, part) in READER_PARTS.iter().enumerate() {
            let is_repeated = READER_PARTS[..index].iter().any(|other| other.is_version_of_it(part.file));

            assert!(family_of(part.file).is_some() && !is_repeated, "{}", part.file);
            assert!(part.bytes > 0, "{}", part.file);
            assert_eq!(part.sha256.len(), DIGEST_LETTERS, "{}", part.file);
            assert!(part.sha256.chars().all(|letter| letter.is_ascii_hexdigit()), "{}", part.file);
        }
    }

    #[test]
    fn a_digest_matches_in_either_case() {
        let part = ReaderPart { sha256: "00aBfF", ..part(1) };

        assert!(part.has_digest(&[0x00, 0xAB, 0xFF]));
        assert!(!part.has_digest(&[0x00, 0xAB, 0xFE]));
        assert!(!part.has_digest(&[0x00, 0xAB]));
    }

    #[test]
    fn only_the_same_file_with_another_number_is_a_version_of_a_part() {
        let reader = part(1);

        assert!(reader.is_version_of_it("capta-reader-1.exe"));
        assert!(reader.is_version_of_it("capta-reader-12.exe"));

        for other in ["capta-reader-1.exe.part", "capta-reader-1.pack", "reader-1.exe", "capta-reader-new.exe"] {
            assert!(!reader.is_version_of_it(other), "{other}");
        }
    }

    #[test]
    fn the_percentage_never_passes_a_hundred_and_a_small_part_still_has_a_size() {
        assert_eq!([0, 430, 1000, 2000].map(|received| part(1000).percent_of(received)), [0, 43, 100, 100]);
        assert_eq!([10, 10_800_000].map(|bytes| part(bytes).megabytes()), [1, 10]);
    }
}
