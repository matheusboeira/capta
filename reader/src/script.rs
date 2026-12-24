use std::{str, sync::Arc};

use rten::{Model, RunOptions, ThreadPool};
use rten_tensor::{NdTensor, prelude::*};

use crate::{
    Failure,
    letters::{Alphabet, Letter},
    operations::known_operations,
};

const MODEL: &[u8] = include_bytes!("../models/read.onnx");
const LETTERS: &str = include_str!("../models/letters.txt");
const NOT_A_PACK: &str = "the file is not a pack of letters and a model";

pub struct Script {
    model: Model,
    alphabet: Alphabet,
}

impl Script {
    pub fn latin() -> Result<Script, Failure> {
        Ok(Script {
            model: known_operations().load_static_slice(MODEL)?,
            alphabet: Alphabet::of(LETTERS),
        })
    }

    pub fn packed_in(pack: &[u8]) -> Result<Script, Failure> {
        let (length, rest) = pack.split_first_chunk().ok_or(NOT_A_PACK)?;
        let (letters, model) = rest.split_at_checked(u32::from_le_bytes(*length) as usize).ok_or(NOT_A_PACK)?;

        Ok(Script {
            model: known_operations().load(model.to_vec())?,
            alphabet: Alphabet::of(str::from_utf8(letters)?),
        })
    }

    pub fn read(&self, line: &NdTensor<f32, 4>, across: f32, lane: &Arc<ThreadPool>) -> Result<Vec<Letter>, Failure> {
        let mut options = RunOptions::default();
        options.thread_pool = Some(lane.clone());
        let chances: NdTensor<f32, 3> = self.model.run_one(line.view().into(), Some(options))?.try_into()?;

        if chances.size(2) != self.alphabet.classes() {
            return Err(NOT_A_PACK.into());
        }

        let step_width = line.size(3) as f32 / chances.size(1) as f32 / across;

        Ok(self.alphabet.letters_in(&chances.to_vec(), step_width))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn pack(letters: &str) -> Vec<u8> {
        [&(letters.len() as u32).to_le_bytes(), letters.as_bytes(), MODEL].concat()
    }

    fn read_with(pack: &[u8]) -> Result<Vec<Letter>, Failure> {
        let lane = Arc::new(ThreadPool::with_num_threads(1));

        Script::packed_in(pack)?.read(&NdTensor::zeros([1, 3, 48, 160]), 1.0, &lane)
    }

    #[test]
    fn a_pack_opens_with_its_letters_and_its_model() {
        assert!(read_with(&pack(LETTERS)).is_ok());
    }

    #[test]
    fn a_file_that_is_not_a_pack_or_has_letters_of_another_one_is_refused() {
        for wrong in [Vec::new(), vec![255; 9], pack(LETTERS)[..2_000].to_vec(), pack("a\nb\n")] {
            assert!(read_with(&wrong).is_err());
        }
    }
}
