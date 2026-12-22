@echo off
rem call :hidden
call :build
goto :eof

:build
echo hi
exit /b 0
