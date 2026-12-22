//! The Rust library sources with the DOS modules added, in a copy. The installed toolchain stays as it is.
use std::path::{Path, PathBuf};

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            let bytes = std::fs::read(entry.path())?;
            // Only what changed, so that cargo does not rebuild std each time; and not with `copy`, which keeps the time
            // of the original, so that cargo would take the new file for an old one.
            if std::fs::read(&target).ok().as_ref() != Some(&bytes) {
                std::fs::write(&target, bytes)?;
            }
        }
    }
    Ok(())
}

pub struct Edit {
    pub file: String,
    pub old: String,
    pub new: String,
}

pub fn parse(patches: &str) -> Vec<Edit> {
    let patches = patches.replace("\r\n", "\n");
    patches
        .split("\n@@ ")
        .skip(1)
        .map(|block| {
            let (file, rest) = block.split_once('\n').expect("a file name");
            let (old, new) = rest.split_once("\n====\n").expect("====");
            Edit { file: file.trim().into(), old: old.into(), new: new.trim_end_matches('\n').into() }
        })
        .collect()
}

/// Returns the `library` directory to build from.
pub fn prepare(overlay: &Path, original: &Path, tools: &Path) -> Result<PathBuf, String> {
    let out = tools.join("std-src/library");
    let err = |p: &Path| {
        let p = p.display().to_string();
        move |e: std::io::Error| format!("{p}: {e}")
    };
    if !original.join("std/src/lib.rs").exists() {
        return Err(format!("{} not found: install the rust-src component", original.display()));
    }
    if !out.join("std/src/lib.rs").exists() {
        println!("copying the Rust library sources");
        copy_tree(original, &out).map_err(err(&out))?;
    }
    let files = overlay.join("files");
    copy_tree(&files, &out).map_err(err(&files))?;
    let patches = overlay.join("patches.txt");
    let edits = parse(&std::fs::read_to_string(&patches).map_err(err(&patches))?);
    let mut names: Vec<&str> = edits.iter().map(|e| e.file.as_str()).collect();
    names.dedup();
    names.sort();
    names.dedup();
    for name in names {
        let source = original.join(name);
        let mut text = std::fs::read_to_string(&source).map_err(err(&source))?;
        for e in edits.iter().filter(|e| e.file == name) {
            let (old, new) = (e.old.trim_end_matches('\n'), &e.new);
            match text.matches(old).count() {
                1 => text = text.replacen(old, new, 1),
                n => return Err(format!("{name}: expected once, found {n} times. Wrong Rust version?\n{old}")),
            }
        }
        let target = out.join(name);
        if std::fs::read_to_string(&target).ok().as_deref() != Some(&text) {
            std::fs::write(&target, text).map_err(err(&target))?;
        }
    }
    Ok(out)
}
