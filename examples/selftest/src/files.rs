use crate::Report;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::Path;

pub fn run(r: &mut Report) {
    let _ = fs::remove_dir_all("STTMP");
    let result = all(r);
    r.check("no unexpected file error", result.is_ok());
    if let Err(e) = result {
        println!("     {e}");
    }
    let _ = fs::remove_dir_all("STTMP");
}

fn all(r: &mut Report) -> io::Result<()> {
    fs::create_dir_all("STTMP/A/B")?;
    r.check("directories", Path::new("STTMP/A/B").is_dir() && fs::create_dir("STTMP").is_err_and(|e| e.kind() == ErrorKind::AlreadyExists));
    let data: Vec<u8> = (0..300_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    fs::write("STTMP/BIG.BIN", &data)?;
    r.check("300 KB written and read back", fs::read("STTMP/BIG.BIN")? == data);
    let meta = fs::metadata("STTMP/BIG.BIN")?;
    r.same("metadata", (meta.len(), meta.is_file(), meta.is_dir()), (300_000, true, false));
    let mut f = OpenOptions::new().read(true).write(true).open("STTMP/BIG.BIN")?;
    let mut four = [0u8; 4];
    f.seek(SeekFrom::Start(123_456))?;
    f.read_exact(&mut four)?;
    let good = four == data[123_456..123_460] && f.stream_position()? == 123_460;
    f.seek(SeekFrom::End(-2))?;
    r.same("seek", (good, f.read(&mut four)?, f.read(&mut four)?), (true, 2, 0));
    f.set_len(1000)?;
    f.seek(SeekFrom::End(0))?;
    f.write_all(b"end")?;
    drop(f);
    r.same("set_len and write", fs::metadata("STTMP/BIG.BIN")?.len(), 1003);
    fs::write("STTMP/LINES.TXT", "one\r\ntwo\n")?;
    write!(OpenOptions::new().append(true).open("STTMP/LINES.TXT")?, "three {}", 3)?;
    let lines: Vec<String> = BufReader::new(File::open("STTMP/LINES.TXT")?).lines().collect::<Result<_, _>>()?;
    r.same("append and lines", lines, ["one", "two", "three 3"].map(String::from).to_vec());
    r.same("copy", fs::copy("STTMP/LINES.TXT", "STTMP/A/COPY.TXT")?, 16);
    fs::rename("STTMP/A/COPY.TXT", "STTMP/A/B/MOVED.TXT")?;
    r.check("rename into another directory", !fs::exists("STTMP/A/COPY.TXT")? && fs::exists("STTMP/A/B/MOVED.TXT")?);
    let mut names: Vec<_> = fs::read_dir("STTMP")?.map(|e| e.map(|e| e.file_name().to_string_lossy().to_uppercase())).collect::<Result<_, _>>()?;
    names.sort();
    r.same("read_dir", names, ["A", "BIG.BIN", "LINES.TXT"].map(String::from).to_vec());
    let kind = |e: io::Result<()>| e.err().map(|e| e.kind());
    r.same("a missing file", kind(File::open("STTMP/NONE.TXT").map(drop)), Some(ErrorKind::NotFound));
    r.same("create_new on an old file", kind(File::create_new("STTMP/BIG.BIN").map(drop)), Some(ErrorKind::AlreadyExists));
    fs::remove_file("STTMP/BIG.BIN")?;
    r.check("remove_file", !Path::new("STTMP/BIG.BIN").exists());
    let here = std::env::current_dir()?;
    std::env::set_current_dir("STTMP/A")?;
    let inside = Path::new("B/MOVED.TXT").exists() && std::path::absolute("X.TXT")?.starts_with(&here);
    std::env::set_current_dir(&here)?;
    r.check("change directory", inside && std::env::current_dir()? == here);
    fs::remove_dir_all("STTMP")?;
    r.check("remove_dir_all", !Path::new("STTMP").exists());
    // All sixteen or so handles DOS leaves to a program, then give them back.
    let open: Vec<File> = std::iter::from_fn(|| File::open(std::env::current_exe().ok()?).ok()).take(8).collect();
    r.check("8 files open at once", open.len() == 8);
    Ok(())
}
