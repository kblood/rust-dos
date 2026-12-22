Rust programs for MS-DOS
========================

Three folders with the same programs:

  I586    Pentium or better, uses the FPU
  I486SX  486 or better, needs no FPU (also for ao486)
  I386    386 or better, needs no FPU

  HELLO0    text, memory and the DPMI host, without Rust's std
  HELLO     the same with std
  SELFTEST  checks numbers, memory, files, time and errors. The last line
            counts the failures; exit code 0 only if there are none
  DEVICES   checks keyboard, mouse driver and screens
  DEMO3D    a small 3D scene:  DEMO3D  or  DEMO3D 640x480
  BEVY1     a tiny game with the Bevy engine's core, without graphics
  CITY      a street of a city game, drawn in software, moved by Bevy:
            CITY  or  CITY 640x480 view 2

DEMO3D and CITY end with Escape. They print frames per second at the end.

Every program needs a 386 or better, DOS 3.3 or later, and extended memory:
2 MB free for the small ones, 8 MB for BEVY1 and CITY. No other file is
needed. HIMEM.SYS is fine; so is Windows 9x.

To keep the text:  SELFTEST > OUT.TXT

Licences: MIT.TXT or APACHE.TXT, as you like, for the programs.
CWSDPMI.TXT is about the DPMI host inside each program.
