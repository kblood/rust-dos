rem The game Skiff of bevy-retro. SKIFF.EXE lies in the root folder. It plays by itself in all of these and then ends.
rem If one hangs, the last line of its .LOG tells where.
call T CHECK SKIFF.EXE --soft --frames 40 --check --picture OUT\CHECK.BMP --log OUT\CHECK.LOG
call T LOOK SKIFF.EXE --soft --frames 500 --picture OUT\LOOK.BMP --log OUT\LOOK.LOG
call T BENCH SKIFF.EXE --soft --bench 400 --log OUT\BENCH.LOG
call T BENCHBIG SKIFF.EXE --soft --size 640x480 --bench 100 --log OUT\BENCHBIG.LOG
