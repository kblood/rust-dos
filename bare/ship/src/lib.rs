//! Puts a DPMI host into the folder of a DOS game that is not one `.EXE`: the host unchanged, its licence text, a note for the user, and
//! the batch file that starts the host and then the game.
//!
//! CWSDPMI's conditions: the binary is not modified (no CWSPARAM run on it), its licence text travels with it, and a document names the
//! sites where the source and the updated binaries are. Another host with the same interface (INT 2Fh AX=1687h) can take its place
//! under its own name.

use std::{error::Error, path::Path};

pub type Res<T> = Result<T, Box<dyn Error>>;

/// The host's file name on the disk (8.3, upper case) and the flags that keep it resident (`-s-` must be last, as its licence
/// document says).
pub const HOST_NAME: &str = "CWSDPMI.EXE";
pub const HOST_FLAGS: &str = "-p -s-";
/// The licence text of the host, as the host's distribution has it (`cwsdpmi.doc`).
pub const LICENCE_NAME: &str = "CWSDPMI.DOC";
pub const CREDIT_NAME: &str = "CREDITS.TXT";
pub const LAUNCH_NAME: &str = "RUN.BAT";

/// The credit that travels with the game. The lines end in CR LF for DOS.
pub const CREDIT: &str = "CREDITS (DOS build)\r\n\
\r\n\
DPMI host: CWSDPMI release 7, by Charles W. Sandmann (1995 to 2010), from the DJGPP project.\r\n\
CWSDPMI.EXE is shipped unmodified. Its licence text is in CWSDPMI.DOC.\r\n\
Its licence says: \"The files in this binary distribution may be redistributed under the GPL (with\r\n\
source) or without the source code provided\".\r\n\
You may have the source and the updated binaries from:\r\n\
\x20\x20source:  https://www.delorie.com/pub/djgpp/current/v2misc/csdpmi7s.zip\r\n\
\x20\x20binary:  https://www.delorie.com/pub/djgpp/current/v2misc/csdpmi7b.zip\r\n";

/// Copies the host and its licence into `folder` (the host under `host_name`, its bytes as they are), writes the credit and the
/// launch file, which starts the host with `HOST_FLAGS` and then `player`. Fails when a name is not 8.3 upper case, a file is
/// missing or empty, or the folder does not exist.
pub fn ship(folder: &Path, host: &Path, licence: &Path, host_name: &str, player: &str) -> Res<String> {
    check_name(host_name)?;
    check_name(player)?;
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()).into());
    }
    let host_bytes = std::fs::read(host).map_err(|e| format!("the host {}: {e}", host.display()))?;
    let licence_bytes = std::fs::read(licence).map_err(|e| format!("the licence {}: {e}", licence.display()))?;
    if host_bytes.is_empty() || licence_bytes.is_empty() {
        return Err("the host or its licence is empty".into());
    }
    std::fs::write(folder.join(host_name), &host_bytes)?;
    std::fs::write(folder.join(LICENCE_NAME), &licence_bytes)?;
    std::fs::write(folder.join(CREDIT_NAME), CREDIT)?;
    std::fs::write(folder.join(LAUNCH_NAME), launch(host_name, player))?;
    Ok(format!("{host_name} ({} bytes), {LICENCE_NAME}, {CREDIT_NAME} and {LAUNCH_NAME} written to {}", host_bytes.len(), folder.display()))
}

/// The launch file: the host first, then the player, in CR LF lines (no redirects: they stop DOSBox's batch file).
pub fn launch(host_name: &str, player: &str) -> String {
    format!("@ECHO OFF\r\n{host_name} {HOST_FLAGS}\r\n{player}\r\n")
}

/// An 8.3 name in upper case: a base of 1 to 8 characters and an extension of 1 to 3, letters, digits, or `_` in the base.
fn check_name(name: &str) -> Res<()> {
    let ok = match name.split_once('.') {
        Some((base, ext)) => {
            let part = |s: &str, max: usize| {
                !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            };
            part(base, 8) && part(ext, 3)
        }
        None => false,
    };
    if ok { Ok(()) } else { Err(format!("{name:?} is not an 8.3 name in upper case").into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_the_host_unchanged_with_its_licence_credit_and_launch_file() {
        let dir = std::env::temp_dir().join(format!("dos-ship-{}", std::process::id()));
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        let host = dir.join("host.src");
        let licence = dir.join("licence.src");
        std::fs::write(&host, b"HOST BYTES").unwrap();
        std::fs::write(&licence, b"LICENCE TEXT").unwrap();

        ship(&game, &host, &licence, HOST_NAME, "PLAY.COM").unwrap();

        assert_eq!(std::fs::read(game.join("CWSDPMI.EXE")).unwrap(), b"HOST BYTES");
        assert_eq!(std::fs::read(game.join(LICENCE_NAME)).unwrap(), b"LICENCE TEXT");
        assert_eq!(std::fs::read_to_string(game.join(CREDIT_NAME)).unwrap(), CREDIT);
        assert_eq!(std::fs::read_to_string(game.join(LAUNCH_NAME)).unwrap(), "@ECHO OFF\r\nCWSDPMI.EXE -p -s-\r\nPLAY.COM\r\n");
        assert!(CREDIT.contains("csdpmi7s.zip") && CREDIT.contains("csdpmi7b.zip"));

        // A host with another name is launched under that name; a name that is not 8.3 upper case is refused.
        assert_eq!(launch("HOST2.EXE", "PLAY.COM"), "@ECHO OFF\r\nHOST2.EXE -p -s-\r\nPLAY.COM\r\n");
        assert!(ship(&game, &host, &licence, "cwsdpmi.exe", "PLAY.COM").is_err());
        assert!(ship(&game, &host, &licence, "TOOLONGNAME.EXE", "PLAY.COM").is_err());
        assert!(ship(&game, &host, &licence, HOST_NAME, "PLAY.COM.X").is_err());
        assert!(ship(&dir.join("missing"), &host, &licence, HOST_NAME, "PLAY.COM").is_err());

        std::fs::remove_dir_all(&dir).ok();
    }
}
