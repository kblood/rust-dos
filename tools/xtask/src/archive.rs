//! Puts a folder into one file for `dos_rt::archive`, which describes the format.
use std::path::Path;

/// `skip`: files and folders that stay out, as paths below `folder`. Returns the number of files and bytes.
pub fn pack(folder: &Path, out: &Path, skip: &[&str]) -> Result<(usize, usize), String> {
    let mut files = Vec::new();
    collect(folder, "", skip, &mut files)?;
    files.sort_by_key(|(name, _)| name.to_ascii_uppercase());
    let index: usize = files.iter().map(|(name, _)| 9 + name.len()).sum();
    let start = 16 + index;
    let total = start + files.iter().map(|(_, data)| data.len()).sum::<usize>();
    let word = |n: usize| u32::try_from(n).map(u32::to_le_bytes).map_err(|_| "an archive ends at 4 GB".to_string());
    let mut all = Vec::with_capacity(total);
    all.extend(b"DOSPACK1");
    all.extend(word(files.len())?);
    all.extend(word(index)?);
    let mut at = start;
    for (name, data) in &files {
        if name.len() > 150 || !name.is_ascii() || name.rsplit('\\').next().is_some_and(|n| n.len() > 100) {
            return Err(format!("{name}: at most 150 ASCII characters, and 100 for the file alone"));
        }
        all.extend(word(at)?);
        all.extend(word(data.len())?);
        all.push(name.len() as u8);
        all.extend(name.as_bytes());
        at += data.len();
    }
    files.iter().for_each(|(_, data)| all.extend(data));
    std::fs::write(out, &all).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok((files.len(), total))
}

fn collect(folder: &Path, below: &str, skip: &[&str], files: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", folder.display());
    for entry in std::fs::read_dir(folder).map_err(err)? {
        let entry = entry.map_err(err)?;
        let name = format!("{below}{}", entry.file_name().to_string_lossy());
        if skip.iter().any(|s| s.replace('/', "\\").eq_ignore_ascii_case(&name)) {
            continue;
        }
        if entry.file_type().map_err(err)?.is_dir() {
            collect(&entry.path(), &format!("{name}\\"), skip, files)?;
        } else {
            files.push((name, std::fs::read(entry.path()).map_err(|e| format!("{}: {e}", entry.path().display()))?));
        }
    }
    Ok(())
}
