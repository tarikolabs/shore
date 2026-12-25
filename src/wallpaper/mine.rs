//! The "My folder" section: the user's own pictures, for PCs where the
//! picture services can't be reached. They come from `wallpapers.folder`, or
//! `data\my-wallpapers` while that is empty. Without any, Windows' own
//! pictures show. Nothing here goes online, and the originals are only read.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::sources::{Picture, THUMB};
use crate::log;
use crate::render::image::save_cut;

/// A picture's name here starts with this, then says which file it is.
pub const PREFIX: &str = "my-";
const MOST: usize = 60;
/// Folders in the folder are looked into this deep.
const DEEP: usize = 2;

/// `wallpapers.folder`, as last seen by the tab.
static FOLDER: Mutex<String> = Mutex::new(String::new());
/// Which file each name stands for, as last listed.
static FILES: Mutex<Vec<(String, PathBuf)>> = Mutex::new(Vec::new());

pub fn set_folder(from_config: &str) {
    let mut f = FOLDER.lock().unwrap_or_else(|e| e.into_inner());
    if *f != from_config {
        *f = from_config.to_string();
    }
}

/// The user's folder; ours is made when it isn't there yet.
pub fn folder() -> PathBuf {
    let chosen = FOLDER.lock().unwrap_or_else(|e| e.into_inner()).trim().to_string();
    if !chosen.is_empty() {
        return PathBuf::from(chosen);
    }
    let d = crate::config::data_dir().join("my-wallpapers");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Where Windows keeps the pictures it comes with.
fn windows_pictures() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"Web\Wallpaper")
}

fn can_show(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["jpg", "jpeg", "png"].iter().any(|k| e.eq_ignore_ascii_case(k)))
}

/// The same file, unchanged, always has the same name (FNV-1a).
fn name_of(path: &Path, len: u64, changed: u64) -> String {
    let text = format!("{}|{len}|{changed}", path.to_string_lossy().to_lowercase());
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{PREFIX}{hash:016x}")
}

fn pictures_in(dir: &Path, deep: usize, out: &mut Vec<(String, PathBuf)>) {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).collect();
    paths.sort();
    for p in paths {
        if out.len() >= MOST {
            return;
        }
        let Ok(m) = std::fs::metadata(&p) else { continue };
        if m.is_dir() {
            if deep > 0 {
                pictures_in(&p, deep - 1, out);
            }
        } else if can_show(&p) {
            let changed = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            out.push((name_of(&p, m.len(), changed), p));
        }
    }
}

/// Day `day`'s pictures: all there are, another one first each day.
pub fn list(day: i64) -> Vec<Picture> {
    let mut found = Vec::new();
    pictures_in(&folder(), DEEP, &mut found);
    if found.is_empty() {
        pictures_in(&windows_pictures(), DEEP, &mut found);
    }
    let title = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut pictures: Vec<Picture> = found.iter().map(|(id, p)| Picture { id: id.clone(), title: title(p) }).collect();
    *FILES.lock().unwrap_or_else(|e| e.into_inner()) = found;
    if !pictures.is_empty() {
        let n = pictures.len() as i64;
        pictures.rotate_left(day.rem_euclid(n) as usize);
    }
    pictures
}

pub fn is_mine(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// The file a name stands for.
fn file(id: &str) -> Option<PathBuf> {
    let known = || FILES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(i, _)| i == id).map(|(_, p)| p.clone());
    known().or_else(|| {
        // Shown from what was kept, before the folder was read.
        list(0);
        known()
    })
}

pub fn bytes(id: &str) -> Result<Vec<u8>, String> {
    let gone = || k!("The picture isn't in the folder any more").to_string();
    std::fs::read(file(id).ok_or_else(gone)?).map_err(|e| {
        log::debug(&format!("reading a picture failed: {e}"));
        gone()
    })
}

/// The small card of a picture, made here instead of fetched.
pub fn write_card(id: &str, to: &Path) -> Result<(), String> {
    let part = to.with_extension("part");
    save_cut(&bytes(id)?, THUMB, &part).map_err(|e| e.message().to_string())?;
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_file_gets_another_name_and_the_same_one_keeps_it() {
        let p = Path::new(r"D:\Pictures\Sea.JPG");
        assert_eq!(name_of(p, 5, 1), name_of(Path::new(r"d:\pictures\sea.jpg"), 5, 1));
        assert_ne!(name_of(p, 5, 1), name_of(p, 5, 2));
        assert_eq!(name_of(p, 5, 1).len(), PREFIX.len() + 16);
    }

    #[test]
    fn pictures_are_found_in_folders_too_and_other_files_left_out() {
        let dir = std::env::temp_dir().join(format!("shore-mine-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("trip")).unwrap();
        for f in ["b.png", "a.JPG", "notes.txt", r"trip\c.jpeg"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let mut got = Vec::new();
        pictures_in(&dir, DEEP, &mut got);
        let names: Vec<_> = got.iter().map(|(_, p)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(names, ["a.JPG", "b.png", "c.jpeg"]);
    }
}
