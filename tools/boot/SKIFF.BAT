rem The game Skiff of bevy-retro, built three times. SKIFF.EXE, SKIFFDX.EXE and SKIFFSX.EXE lie in the root folder.
rem It plays by itself in all of these.
call T CHECK5 SKIFF.EXE --frames 500 --check --picture OUT\CHECK5.BMP
call T CHECKDX SKIFFDX.EXE --frames 500 --check
call T CHECKSX SKIFFSX.EXE --frames 500 --check
call T BENCH5 SKIFF.EXE --soft --bench 400
call T BENCHDX SKIFFDX.EXE --soft --bench 400
call T BENCHSX SKIFFSX.EXE --soft --bench 400
call T BENCHBIG SKIFF.EXE --soft --size 640x480 --bench 100
