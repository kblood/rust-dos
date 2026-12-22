@echo off
rem CALL T name program words...
rem The text goes to OUT\name.TXT, the exit code to OUT\SUMMARY.TXT.
set N=%1
set P=%2
shift
shift
set W=
:more
if "%1"=="" goto run
set W=%W% %1
shift
goto more
:run
echo %N% started: %P%%W%
echo %N% started: %P%%W% >> OUT\SUMMARY.TXT
%P%%W% > OUT\%N%.TXT
if errorlevel 0 set CODE=0
if errorlevel 1 set CODE=1
if errorlevel 2 set CODE=2
if errorlevel 3 set CODE=3
if errorlevel 7 set CODE=7
if errorlevel 101 set CODE=101
if errorlevel 134 set CODE=134
if errorlevel 255 set CODE=255
echo %N% exit=%CODE% >> OUT\SUMMARY.TXT
