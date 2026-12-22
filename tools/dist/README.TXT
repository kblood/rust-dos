Rust programs for MS-DOS
========================

The same programs for several kinds of machine:

  I586    Pentium, or a 486 with FPU
  I486DX  486 with FPU, code ordered for that processor
  I486SX  486 or better, needs no FPU (also for ao486)
  I386    386 or better, needs no FPU (if there)

  HELLO0    text, memory and the DPMI host, without Rust's std
  HELLO     the same with std
  SELFTEST  checks numbers, memory, files, time and errors. The last line
            counts the failures; exit code 0 only if there are none
  DEVICES   checks keyboard, mouse driver and screens
  GLIDE1    draws a trial picture with a Glide 2.x card and checks it. Needs the
            card's driver, GLIDE2X.OVL, beside the program
  DEMO3D    a small 3D scene:  DEMO3D  or  DEMO3D 640x480
  BEVY1     a tiny game with the Bevy engine's core, without graphics
  CITY      a street of a city game, drawn in software, moved by Bevy:
            CITY  or  CITY 640x480 view 2  or  CITY low  for slow machines
            CITY glide  draws with a Glide 2.x card
            CITY check  draws twenty pictures and compares them with a PC's

DEMO3D and CITY end with Escape. They print frames per second at the end.

Memory: 2 MB is enough for HELLO, 4 MB for the others. No other file is
needed. Tested in emulators (DOSBox-X, FreeDOS 1.4 in QEMU) and on two 486
processors rebuilt in an FPGA. Not tested on an old PC, nor with a 3D card.

To keep the text:  SELFTEST > OUT.TXT

Licences: MIT.TXT or APACHE.TXT, as you like, for the programs.
CWSDPMI.TXT is about the DPMI host inside each program.
