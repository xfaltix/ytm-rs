//! Local files: several music folders and own playlists. Std only.
use std::{collections::BTreeMap, fs, io, path::{Path, PathBuf}};

/// What the player decodes without extra features.
const EXT: [&str; 3] = ["mp3", "m4a", "aac"];

#[derive(Default, Debug)]
pub struct Library {
    pub folders: Vec<PathBuf>,
    pub playlists: BTreeMap<String, Vec<PathBuf>>,
}

impl Library {
    pub fn add_folder(&mut self, dir: PathBuf) {
        if !self.folders.contains(&dir) { self.folders.push(dir); }
    }
    pub fn remove_folder(&mut self, dir: &Path) {
        self.folders.retain(|f| f != dir);
    }
    /// All songs of all folders, subfolders included. Disk work: not on the UI thread.
    pub fn scan(&self) -> Vec<PathBuf> {
        let mut todo = self.folders.clone();
        let mut found = Vec::new();
        while let Some(dir) = todo.pop() {
            let Ok(entries) = fs::read_dir(dir) else { continue };
            for e in entries.flatten() {
                let Ok(kind) = e.file_type() else { continue };
                let p = e.path();
                if kind.is_dir() {
                    todo.push(p);
                } else if p.extension().and_then(|x| x.to_str())
                    .is_some_and(|x| EXT.iter().any(|k| k.eq_ignore_ascii_case(x))) {
                    found.push(p);
                }
            }
        }
        found.sort();
        found.dedup();
        found
    }
    /// Adds a song, creating the playlist if needed.
    pub fn add_to(&mut self, list: &str, song: PathBuf) {
        let songs = self.playlists.entry(list.replace(['\t', '\n', '\r'], " ")).or_default();
        if !songs.contains(&song) { songs.push(song); }
    }
    pub fn remove_from(&mut self, list: &str, song: &Path) {
        if let Some(songs) = self.playlists.get_mut(list) { songs.retain(|s| s != song); }
    }
    /// One entry per line: F\tfolder, P\tname, S\tsong.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        let mut out = String::new();
        for f in &self.folders { out += &format!("F\t{}\n", f.display()); }
        for (name, songs) in &self.playlists {
            out += &format!("P\t{name}\n");
            for s in songs { out += &format!("S\t{}\n", s.display()); }
        }
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, out)?;
        fs::rename(tmp, file)
    }
    pub fn load(file: &Path) -> io::Result<Self> {
        let mut lib = Self::default();
        let mut list = None;
        for line in fs::read_to_string(file)?.lines() {
            match line.split_once('\t') {
                Some(("F", v)) => lib.add_folder(v.into()),
                Some(("P", v)) => { lib.playlists.entry(v.into()).or_default(); list = Some(v.to_owned()); }
                Some(("S", v)) => if let Some(l) = &list { lib.add_to(l, v.into()) },
                _ => {}
            }
        }
        Ok(lib)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!("ytm-local-{}", std::process::id()));
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub/a.MP3"), "").unwrap();
        fs::write(dir.join("b.txt"), "").unwrap();
        let mut lib = Library::default();
        lib.add_folder(dir.clone());
        let songs = lib.scan();
        assert_eq!(songs.len(), 1);
        lib.add_to("Mix", songs[0].clone());
        lib.save(&dir.join("lib.txt")).unwrap();
        let back = Library::load(&dir.join("lib.txt")).unwrap();
        assert_eq!((back.folders, back.playlists), (lib.folders, lib.playlists));
        fs::remove_dir_all(dir).unwrap();
    }
}
