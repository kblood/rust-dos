//! Long names from an archive, and threads that run in turn. Only DOS has either.
use crate::Report;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;
use std::{fs, thread};

const FILES: [(&str, &[u8]); 4] = [
    ("Cars\\a_long_name_for_a_car.json", b"{\"wheels\": 4}"),
    ("Cars\\Parts\\door.txt", b"left"),
    ("Cars\\Parts\\window.txt", b""),
    ("readme-first.md", b"0123456789"),
];

pub fn run(r: &mut Report) {
    let result = all(r);
    r.check("no unexpected archive error", result.is_ok());
    if let Err(e) = result {
        println!("     {e}");
    }
    threads(r);
}

fn all(r: &mut Report) -> io::Result<()> {
    let index: usize = FILES.iter().map(|(name, _)| 9 + name.len()).sum();
    let mut data = b"DOSPACK1".to_vec();
    data.extend((FILES.len() as u32).to_le_bytes());
    data.extend((index as u32).to_le_bytes());
    let mut at = 16 + index as u32;
    for (name, text) in FILES {
        data.extend(at.to_le_bytes());
        data.extend((text.len() as u32).to_le_bytes());
        data.push(name.len() as u8);
        data.extend(name.bytes());
        at += text.len() as u32;
    }
    FILES.iter().for_each(|(_, text)| data.extend(*text));
    let home = std::env::current_exe()?.with_file_name("STPACK.DAT");
    fs::write(&home, data)?;
    r.check("an archive is mounted", dos_rt::archive::mount(b"STPACK.DAT", b"stdata").is_ok());
    let root = home.with_file_name("stdata");

    r.same("a long name", fs::read_to_string(root.join("cars/A_Long_Name_For_A_Car.json"))?.as_str(), "{\"wheels\": 4}");
    let around = root.join("cars/parts/../../cars/./parts/door.txt");
    r.same("a winding path", fs::read_to_string(around)?.as_str(), "left");
    let meta = fs::metadata(root.join("readme-first.md"))?;
    let folder = fs::metadata(root.join("cars"))?;
    r.same("sizes and folders", (meta.len(), meta.is_file(), folder.is_dir(), root.is_dir()), (10, true, true, true));
    let missing = |p: &str| fs::read(root.join(p)).is_err_and(|e| e.kind() == ErrorKind::NotFound);
    r.check("what is missing is not found", missing("car") && missing("cars/parts/door") && !root.join("cars/part").exists());
    r.check("read only", fs::OpenOptions::new().write(true).open(root.join("readme-first.md")).is_err());
    let list = |p: &Path| -> io::Result<Vec<String>> {
        fs::read_dir(p)?.map(|e| e.map(|e| format!("{}{}", e.file_name().display(), if e.path().is_dir() { "/" } else { "" }))).collect()
    };
    r.same("list the archive", list(&root)?, vec!["Cars/".into(), "readme-first.md".into()]);
    r.same("list a folder", list(&root.join("cars"))?, vec!["a_long_name_for_a_car.json".to_string(), "Parts/".into()]);

    // Two files at once share one DOS handle.
    let (mut a, mut b) = (fs::File::open(root.join("readme-first.md"))?, fs::File::open(root.join("cars/parts/door.txt"))?);
    let (mut two, mut rest) = ([0; 2], String::new());
    a.read_exact(&mut two)?;
    b.read_exact(&mut two)?;
    a.seek(SeekFrom::Current(3))?;
    a.read_to_string(&mut rest)?;
    let end = a.seek(SeekFrom::End(-1))?;
    r.same("two open files", (&two, rest.as_str(), end), (b"le", "56789", 9));
    r.check("ordinary files beside it", fs::metadata(&home)?.len() > 100);
    Ok(())
}

fn threads(r: &mut Report) {
    dos_rt::threads::in_turn(true);
    r.same("a thread in turn", thread::spawn(|| 6 * 7).join().ok(), Some(42));
    let (send, receive) = std::sync::mpsc::channel();
    let mut squares = [0; 5];
    thread::scope(|s| {
        for (i, square) in squares.iter_mut().enumerate() {
            let send = send.clone();
            s.spawn(move || {
                *square = i * i;
                send.send(i).unwrap();
            });
        }
    });
    drop(send);
    r.same("threads that borrow, and a channel", (squares, receive.iter().sum::<usize>()), ([0, 1, 4, 9, 16], 10));
    dos_rt::threads::in_turn(false);
}
