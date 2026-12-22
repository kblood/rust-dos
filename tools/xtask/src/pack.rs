//! ELF from `rust-lld` to a DOS .EXE: the CWSDPMI stub, then a go32 COFF image with three sections.
use std::path::Path;

fn u16_at(b: &[u8], at: usize) -> u32 {
    u16::from_le_bytes([b[at], b[at + 1]]) as u32
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

struct Section {
    address: u32,
    size: u32,
    data: Vec<u8>,
}

pub fn sections(elf: &[u8]) -> Result<Vec<(String, u32, u32, u32, u32)>, String> {
    if elf.get(..6) != Some(b"\x7FELF\x01\x01") || u16_at(elf, 18) != 3 {
        return Err("not a 32-bit x86 ELF file".into());
    }
    let (table, count, names) = (u32_at(elf, 32) as usize, u16_at(elf, 48) as usize, u16_at(elf, 50) as usize);
    let header = |i: usize| &elf[table + i * 40..table + i * 40 + 40];
    let names = u32_at(header(names), 16) as usize;
    Ok((0..count)
        .map(|i| {
            let h = header(i);
            let name = &elf[names + u32_at(h, 0) as usize..];
            let name = &name[..name.iter().position(|b| *b == 0).unwrap()];
            // name, address, file offset, size, flags
            (String::from_utf8_lossy(name).into(), u32_at(h, 12), u32_at(h, 16), u32_at(h, 20), u32_at(h, 8))
        })
        .collect())
}

pub fn pack(elf: &Path, stub: &Path, out: &Path) -> Result<usize, String> {
    let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    let elf = read(elf)?;
    let mut found: [Option<Section>; 3] = [None, None, None];
    for (name, address, offset, size, flags) in sections(&elf)? {
        const ALLOC: u32 = 2;
        if flags & ALLOC == 0 || size == 0 {
            continue;
        }
        let slot = match name.as_str() {
            ".text" => 0,
            ".data" => 1,
            ".bss" => 2,
            other => return Err(format!("section {other} is not placed by dos.ld")),
        };
        let data = if slot == 2 { vec![] } else { elf[offset as usize..(offset + size) as usize].to_vec() };
        found[slot] = Some(Section { address, size, data });
    }
    let [text, data, bss] = found;
    let text = text.ok_or("no .text")?;
    let bss = bss.ok_or("no .bss")?;
    let data = data.unwrap_or(Section { address: bss.address, size: 0, data: vec![] });

    let round = |n: usize| n.next_multiple_of(512);
    let text_at = 512;
    let data_at = text_at + round(text.data.len());
    let entry = u32_at(&elf, 24);

    let mut coff = Vec::new();
    let w16 = |v: &mut Vec<u8>, x: u16| v.extend(x.to_le_bytes());
    let w32 = |v: &mut Vec<u8>, x: u32| v.extend(x.to_le_bytes());
    // File header: i386, three sections, no symbols, 28 bytes of optional header, "executable, stripped".
    w16(&mut coff, 0x014C);
    w16(&mut coff, 3);
    [0, 0, 0].iter().for_each(|x| w32(&mut coff, *x));
    w16(&mut coff, 28);
    w16(&mut coff, 0x010F);
    w16(&mut coff, 0x010B);
    w16(&mut coff, 0);
    for x in [text.size, data.size, bss.size, entry, text.address, data.address] {
        w32(&mut coff, x);
    }
    for (name, s, at, flags) in [
        (b".text\0\0\0", &text, text_at, 0x20u32),
        (b".data\0\0\0", &data, data_at, 0x40),
        (b".bss\0\0\0\0", &bss, 0, 0x80),
    ] {
        coff.extend(name);
        for x in [s.address, s.address, s.size, at as u32, 0, 0, 0, flags] {
            w32(&mut coff, x);
        }
    }
    coff.resize(text_at, 0);
    coff.extend(&text.data);
    coff.resize(data_at, 0);
    coff.extend(&data.data);
    coff.resize(round(coff.len()), 0);

    let mut exe = read(stub)?;
    // The stub finds the image at the end of its own MZ size.
    let last = u16_at(&exe, 2) as usize;
    let pages = u16_at(&exe, 4) as usize;
    let mz = pages * 512 - if last == 0 { 0 } else { 512 - last };
    if &exe[..2] != b"MZ" || mz > exe.len() {
        return Err("the stub is not an MZ program".into());
    }
    exe.truncate(mz);
    exe.extend(coff);
    std::fs::write(out, &exe).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(exe.len())
}
