rem The game Skiff of bevy-retro. SKIFF.EXE lies in the root folder. It plays by itself in all of these.
call T CHECK SKIFF.EXE --frames 500 --check --picture OUT\CHECK.BMP
call T BENCH SKIFF.EXE --soft --bench 400
call T BENCHBIG SKIFF.EXE --soft --size 640x480 --bench 100
