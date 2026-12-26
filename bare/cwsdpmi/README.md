# CWSDPMI release 7

`CWSDPMI.EXE` is a DPMI host: it lets a program run in 32-bit protected mode. `CWSDPMI.DOC` is its licence text, which travels with it.
Both are shipped unmodified: no CWSPARAM or STUBEDIT is run on them. Do not edit them.

- Author and licence: Charles W. Sandmann, 1995 to 2010, from the DJGPP project. The file says the files may be
  redistributed under the GPL (with source) or without the source code provided, with the notice to users below.
- Source (the CWSDPMI source, for users who want it): https://www.delorie.com/pub/djgpp/current/v2misc/csdpmi7s.zip
- Binary distribution this came from: https://www.delorie.com/pub/djgpp/current/v2misc/csdpmi7b.zip
  (`bin/CWSDPMI.EXE` and `bin/cwsdpmi.doc` in that zip).

Why it lies here: its two sites are not always there, and a build must not depend on them. Both files are byte for byte those of the
zip named above, whose own checksum stands in `tools/xtask/src/setup.rs`; `SHA256SUMS` has theirs. The programs that `cargo xtask pack`
makes carry the same release as a stub, `CWSDSTUB.EXE` from the same zip, and need no file beside them.

`../ship` puts both files into a game's folder, with the note to users that the licence asks for.
