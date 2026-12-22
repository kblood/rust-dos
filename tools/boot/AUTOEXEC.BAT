@echo off
rem Runs JOB.BAT and leaves its results in OUT. OUT\DONE.TXT is written last.
set PATH=C:\
rem Rust's error messages go where the rest of the text goes.
set STDERR=OUT
C:
cd \
if exist OUT\DONE.TXT del OUT\DONE.TXT
if exist OUT\SUMMARY.TXT del OUT\SUMMARY.TXT
ver /r > OUT\MACHINE.TXT
mem >> OUT\MACHINE.TXT
echo RUST-DOS JOB IS RUNNING
call JOB.BAT
rem In two pieces, so that the whole mark is on the disk only when it is true.
set MARK=FINISHED
echo RUST-DOS-JOB-%MARK% > OUT\DONE.TXT
cls
type OUT\SUMMARY.TXT
echo RUST-DOS-JOB-%MARK%
if exist POWEROFF.TXT FDAPM POWEROFF
