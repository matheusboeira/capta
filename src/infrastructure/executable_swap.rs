use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{self, Command},
};

use windows::Win32::{
    Foundation::CloseHandle,
    System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
};

use crate::application::ports::ExecutableSwap;

const REPLACED_ARGUMENT: &str = "--replaced";
const FRESH_EXTENSION: &str = "exe.new";
const OLD_EXTENSION: &str = "exe.old";
const OLD_PROCESS_WAIT_MS: u32 = 10_000;

pub struct RunningExecutable;

impl ExecutableSwap for RunningExecutable {
    fn replace(&self, executable: &[u8]) -> bool {
        env::current_exe().and_then(|current| replace(&current, executable)).is_ok()
    }

    fn restart(&self) -> bool {
        let started = env::current_exe()
            .and_then(|current| Command::new(current).arg(REPLACED_ARGUMENT).arg(process::id().to_string()).spawn());

        started.is_ok()
    }
}

pub fn replace(current: &Path, executable: &[u8]) -> io::Result<()> {
    let (fresh, old) = (current.with_extension(FRESH_EXTENSION), old_copy_of(current));
    fs::write(&fresh, executable)?;
    let _ = fs::remove_file(&old);
    fs::rename(current, &old)?;

    fs::rename(&fresh, current).inspect_err(|_| {
        let _ = fs::rename(&old, current);
    })
}

pub fn finish_replacing() -> bool {
    let replaced = replaced_process(env::args().skip(1));

    if let Some(replaced) = replaced {
        wait_for_exit(replaced);
    }

    if let Ok(current) = env::current_exe() {
        let _ = fs::remove_file(old_copy_of(&current));
    }

    replaced.is_some()
}

fn replaced_process(mut arguments: impl Iterator<Item = String>) -> Option<u32> {
    let flag = arguments.next()?;

    (flag == REPLACED_ARGUMENT).then(|| arguments.next()?.parse().ok())?
}

fn old_copy_of(current: &Path) -> PathBuf {
    current.with_extension(OLD_EXTENSION)
}

fn wait_for_exit(process_id: u32) {
    let Ok(process) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, process_id) }) else {
        return;
    };

    unsafe {
        WaitForSingleObject(process, OLD_PROCESS_WAIT_MS);
        let _ = CloseHandle(process);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(list: &[&str]) -> impl Iterator<Item = String> {
        list.iter().map(|argument| argument.to_string()).collect::<Vec<_>>().into_iter()
    }

    #[test]
    fn the_new_process_learns_which_one_it_replaced() {
        assert_eq!(replaced_process(arguments(&["--replaced", "4242"])), Some(4242));
        assert_eq!(replaced_process(arguments(&[])), None);
        assert_eq!(replaced_process(arguments(&["--replaced"])), None);
        assert_eq!(replaced_process(arguments(&["--other", "4242"])), None);
    }

    #[test]
    fn replacing_keeps_the_path_and_sets_the_old_copy_aside() {
        let folder = env::temp_dir().join(format!("capta-swap-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        let current = folder.join("capta.exe");
        fs::write(&current, b"old").unwrap();

        replace(&current, b"new").unwrap();

        assert_eq!(fs::read(&current).unwrap(), b"new");
        assert_eq!(fs::read(old_copy_of(&current)).unwrap(), b"old");
        assert!(!current.with_extension(FRESH_EXTENSION).exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
