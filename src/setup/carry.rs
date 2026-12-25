//! A new copy started from a folder of its own takes along what the copy
//! before it kept: people unpack a new zip beside the old one, and would
//! otherwise find their notes, pins and settings gone.

use std::io;
use std::path::{Path, PathBuf};

use crate::log;

const CONFIG: &str = "config.toml";
/// Which version last used the folder. Copies up to Shore 10 left none.
const VERSION: &str = "version.txt";
/// Not to be taken along: how the other copy found Windows' taskbar, and
/// work it had under way.
const STAYS: [&str; 3] = ["taskbar-hidden.txt", "update", "work"];

/// Fills `new` from the copy whose program is (or was) `before`, when `new`
/// has never been used. Call it once that copy has ended.
pub fn start(before: Option<&str>, new: &Path) {
    if let Some(old) = before.and_then(data_of) {
        match bring(&old, new) {
            Ok(true) => log::debug("took along what the copy before kept"),
            Ok(false) => {}
            Err(e) => {
                // Not marked as used: the next start tries again.
                log::debug(&format!("taking along the old data failed: {e}"));
                return;
            }
        }
    }
    if let Err(e) = std::fs::create_dir_all(new).and_then(|()| std::fs::write(new.join(VERSION), crate::update::version_name())) {
        log::debug(&format!("the version couldn't be noted: {e}"));
    }
}

/// The `data` folder beside a program named as Windows' Run entry does.
fn data_of(program: &str) -> Option<PathBuf> {
    Path::new(program.trim().trim_matches('"')).parent().map(|d| d.join("data")).filter(|d| d.is_absolute())
}

/// Whether anything was copied. What is there already is never replaced.
fn bring(old: &Path, new: &Path) -> io::Result<bool> {
    if !old.is_dir() || new.join(CONFIG).exists() || new.join(VERSION).exists() {
        return Ok(false);
    }
    std::fs::create_dir_all(new)?;
    if old.canonicalize()? == new.canonicalize()? {
        return Ok(false);
    }
    copy_all(old, new, true)?;
    // Last: were it there after a copy cut short, the rest would never follow.
    if let Ok(text) = std::fs::read_to_string(old.join(CONFIG)) {
        let text = if old.join(VERSION).exists() { text } else { without_theme(&text) };
        std::fs::write(new.join(CONFIG), text)?;
    }
    Ok(true)
}

fn copy_all(from: &Path, to: &Path, top: bool) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for f in std::fs::read_dir(from)? {
        let f = f?;
        let name = f.file_name();
        if top && (name == CONFIG || STAYS.iter().any(|s| name == *s)) {
            continue;
        }
        let (kind, there) = (f.file_type()?, to.join(&name));
        if kind.is_dir() {
            copy_all(&f.path(), &there, false)?;
        } else if kind.is_file() && !there.exists() {
            // One file in use elsewhere is no reason to lose the others.
            if let Err(e) = std::fs::copy(f.path(), &there) {
                log::debug(&format!("one file stayed behind: {e}"));
            }
        }
    }
    Ok(())
}

/// The first copies had no colours of Shore's own, so what was chosen there
/// would hide them.
fn without_theme(text: &str) -> String {
    let mut top = true;
    text.split_inclusive('\n')
        .filter(|l| {
            top &= !l.trim_start().starts_with('[');
            !(top && l.split_once('=').is_some_and(|(k, _)| k.trim() == "theme"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("np-carry-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_new_folder_gets_what_the_old_one_kept() {
        let d = folder("new");
        let (old, new) = (d.join("old"), d.join("new"));
        std::fs::create_dir_all(old.join("clipboard")).unwrap();
        std::fs::write(old.join("notes.json"), "n").unwrap();
        std::fs::write(old.join("clipboard/a.png"), "a").unwrap();
        std::fs::write(old.join("taskbar-hidden.txt"), "x").unwrap();
        std::fs::write(old.join(CONFIG), "theme = \"glass\"\n[general]\nlanguage = \"tr\"\n").unwrap();
        assert!(bring(&old, &new).unwrap());
        assert_eq!(std::fs::read_to_string(new.join("notes.json")).unwrap(), "n");
        assert_eq!(std::fs::read_to_string(new.join("clipboard/a.png")).unwrap(), "a");
        assert_eq!(std::fs::read_to_string(new.join(CONFIG)).unwrap(), "[general]\nlanguage = \"tr\"\n");
        assert!(!new.join("taskbar-hidden.txt").exists(), "how the other one found the taskbar is its own");
        assert!(!bring(&old, &new).unwrap(), "only once");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_folder_in_use_is_left_alone_and_a_later_theme_is_kept() {
        let d = folder("used");
        let (old, new) = (d.join("old"), d.join("new"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join(CONFIG), "theme = \"rose\"\n").unwrap();
        std::fs::write(old.join(VERSION), "12").unwrap();
        std::fs::write(new.join("notes.json"), "mine").unwrap();
        std::fs::write(old.join("notes.json"), "theirs").unwrap();
        assert!(bring(&old, &new).unwrap());
        assert_eq!(std::fs::read_to_string(new.join(CONFIG)).unwrap(), "theme = \"rose\"\n");
        assert_eq!(std::fs::read_to_string(new.join("notes.json")).unwrap(), "mine");
        std::fs::write(old.join(CONFIG), "theme = \"black\"\n").unwrap();
        assert!(!bring(&old, &new).unwrap());
        assert!(!bring(&old, &old).unwrap());
        assert!(!bring(&d.join("nowhere"), &d.join("fresh")).unwrap());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn only_the_chosen_theme_is_left_out_not_the_users_own_ones() {
        let t = "# mine\ntheme = \"glass\"\npanels = [\"music\"]\n[themes.a]\ntint = \"#000000\"\n[x]\ntheme = 1\n";
        assert_eq!(without_theme(t), "# mine\npanels = [\"music\"]\n[themes.a]\ntint = \"#000000\"\n[x]\ntheme = 1\n");
    }

    #[test]
    fn a_run_entry_leads_to_its_data() {
        assert_eq!(data_of("\"C:\\Shore\\Shore.exe\""), Some(PathBuf::from("C:\\Shore").join("data")));
        assert_eq!(data_of("Shore.exe"), None);
    }
}
