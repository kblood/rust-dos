rem What to run: CALL T, a name of at most 8 characters, the program, its words.
call T TEST586 I586\SELFTEST.EXE time
call T TEST486 I486DX\SELFTEST.EXE time
call T TESTSX I486SX\SELFTEST.EXE time
call T DEVICES I586\DEVICES.EXE
rem The same twenty pictures as on a PC?
call T PICS586 I586\CITY.EXE check
call T PICS486 I486DX\CITY.EXE check
call T PICSSX I486SX\CITY.EXE check
rem How fast? The four views, and where the time goes.
call T VIEW1 I586\CITY.EXE view 1 frames 60
call T VIEW2 I586\CITY.EXE view 2 frames 60
call T VIEW3 I586\CITY.EXE view 3 frames 60
call T VIEW4 I586\CITY.EXE view 4 frames 60
call T SPLIT1 I586\CITY.EXE split view 1 frames 60
call T SPLIT3 I586\CITY.EXE split view 3 frames 60
call T LOW1 I586\CITY.EXE low view 1 frames 60
call T LOW3 I586\CITY.EXE low view 3 frames 60
rem Code for a 486 with and without FPU.
call T DX1 I486DX\CITY.EXE view 1 frames 60
call T SX1 I486SX\CITY.EXE view 1 frames 60
rem 640x480 through the ET4000's own register and through the VESA BIOS.
call T BIG I586\CITY.EXE 640x480 frames 30
call T BIGVESA I586\CITY.EXE 640x480 vesa frames 30
