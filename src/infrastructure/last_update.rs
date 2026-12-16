use std::{env, fs};

use windows::core::{PCWSTR, w};

use super::registry;
use crate::{
    application::ports::{ReleaseFeed, UpdateMemory},
    domain::release::Release,
};

const KEY: PCWSTR = w!("Software\\capta");
const LAST_UPDATE: PCWSTR = w!("LastUpdate");

pub struct LastUpdate;

impl UpdateMemory for LastUpdate {
    fn remember_update(&self, release: &Release) {
        remember_at(KEY, release);
    }
}

impl ReleaseFeed for LastUpdate {
    fn manifest(&self) -> Option<String> {
        registry::read_text(KEY, LAST_UPDATE)
    }

    fn download(&self, url: &str) -> Option<Vec<u8>> {
        fs::read(url).ok()
    }
}

fn remember_at(key: PCWSTR, release: &Release) {
    let Ok(updated) = env::current_exe() else {
        return;
    };

    let here = Release { url: updated.display().to_string(), ..release.clone() };
    let _ = registry::write_text(key, LAST_UPDATE, &here.manifest());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::release::Version, infrastructure::registry::tests::clean_up};

    #[test]
    fn the_last_update_is_remembered_with_the_place_of_the_copy_that_took_it() {
        let key = w!("Software\\capta-tests\\last-update");
        let release = Release {
            version: Version::parse("0.9.1").unwrap(),
            url: "https://example.com/capta.exe".into(),
            signature: vec![0x00, 0xff, 0x7a],
        };

        remember_at(key, &release);
        let remembered = registry::read_text(key, LAST_UPDATE).and_then(|manifest| Release::parse(&manifest)).unwrap();
        clean_up(key);

        assert_eq!((remembered.version, &remembered.signature), (release.version, &release.signature));
        assert_eq!(LastUpdate.download(&remembered.url), fs::read(env::current_exe().unwrap()).ok());
    }
}
