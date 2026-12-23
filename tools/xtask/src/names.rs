//! A program holds the names of source files, for the messages of a panic. Left alone they begin with the folders of the
//! PC that built it, often with a person's name in them. Here they get short names, and the finished program is searched.
use std::path::{Path, PathBuf};

/// A folder and what stands in its place.
pub type Folder = (PathBuf, String);

/// Everything that is the same for all programs, so that a change of the game does not compile Bevy again.
pub fn common(repo: &Path, tools: &Path) -> Vec<Folder> {
    [(repo.to_path_buf(), "rust-dos"), (tools.to_path_buf(), "build"), (tools.join("cargo"), "cargo"), (tools.join("std-src/library"), "rust")]
        .into_iter()
        .map(|(folder, name)| (std::path::absolute(&folder).unwrap_or(folder), name.into()))
        .collect()
}

/// rustc takes the last one that fits, so the innermost come last.
pub fn flags(mut folders: Vec<Folder>) -> Vec<String> {
    folders.sort_by_key(|(folder, _)| folder.components().count());
    folders.iter().map(|(folder, name)| format!("--remap-path-prefix={}={name}", folder.display())).collect()
}

/// The packages with a folder of their own in what `cargo tree --prefix none --format {p}` says: `name v1.2.3 (folder)`.
/// Each as `name@1.2.3` and its folder.
pub fn local(tree: &str) -> Vec<(String, Folder)> {
    let mut all: Vec<(String, Folder)> = tree.lines().filter_map(package).collect();
    all.sort();
    all.dedup();
    all
}
fn package(line: &str) -> Option<(String, Folder)> {
    let mut words = line.trim_end().trim_end_matches(" (*)").splitn(3, ' ');
    let (name, version, place) = (words.next()?, words.next()?.strip_prefix('v')?, words.next()?);
    let folder = PathBuf::from(place.trim_start_matches("(proc-macro) ").strip_prefix('(')?.strip_suffix(')')?);
    folder.is_absolute().then(|| (format!("{name}@{version}"), (folder, name.into())))
}

/// How often the name of each folder is in a program, for those that are.
fn left(program: &[u8], folders: &[PathBuf]) -> Vec<(String, usize)> {
    let plain = |b: &[u8]| b.iter().map(|b| if *b == b'\\' { b'/' } else { b.to_ascii_lowercase() }).collect::<Vec<u8>>();
    let program = plain(program);
    let count = |folder: &PathBuf| {
        // "/" or "C:\" would be anywhere.
        folder.parent()?;
        let name = folder.display().to_string();
        let wanted = plain(name.as_bytes());
        let first = *wanted.first()?;
        let places = program.iter().enumerate().filter(|(i, b)| **b == first && program[*i..].starts_with(&wanted)).count();
        (places > 0).then_some((name, places))
    };
    folders.iter().filter_map(count).collect()
}

/// Tells of folders of this PC in a finished program. Not a fault: a game may hold one on purpose, as with `env!`.
pub fn check(program: &Path, folders: impl IntoIterator<Item = PathBuf>) -> Result<(), String> {
    let bytes = std::fs::read(program).map_err(|e| format!("{}: {e}", program.display()))?;
    let mut folders: Vec<PathBuf> = folders.into_iter().chain(std::env::home_dir()).collect();
    folders.sort();
    folders.dedup();
    for (name, places) in left(&bytes, &folders) {
        println!("NOTE: {} holds the name of a folder of this PC in {places} places: {name}", program.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_innermost_folder_comes_last() {
        let all = vec![("/a/b/c".into(), "c".into()), ("/a".into(), "a".into()), ("/a/b".into(), "b".into())];
        assert_eq!(flags(all), ["--remap-path-prefix=/a=a", "--remap-path-prefix=/a/b=b", "--remap-path-prefix=/a/b/c=c"]);
    }

    #[test]
    fn packages_with_a_folder() {
        let here = env!("CARGO_MANIFEST_DIR");
        let tree = format!("game v0.1.0 ({here})\nglam v0.32.1\nx v1.0.0 (https://example.org/x#1)\nm v2.0.0 (proc-macro) ({here}) (*)\ngame v0.1.0 ({here}) (*)\n");
        assert_eq!(local(&tree), [("game@0.1.0".into(), (here.into(), "game".into())), ("m@2.0.0".into(), (here.into(), "m".into()))]);
    }

    #[test]
    fn a_folder_is_found_however_it_is_written() {
        let folders = ["C:/Users/Some One".into(), "C:/other/place".into(), "/".into()];
        let found = left(b"..c:\\users\\some one\\.cargo\\a.rs C:/Users/Some One/b.rs..", &folders);
        assert_eq!(found, [("C:/Users/Some One".to_string(), 2)]);
    }
}
