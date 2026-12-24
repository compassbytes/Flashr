@echo off
title Flashr network install
color f1
echo.
echo   Flashr - Windows network install
echo   Connecting to the Flashr server @SRV@ ...
wpeinit
@FIND@
if defined ISO if exist %ISO%\setup.exe goto go
set ISO=Z:
set n=0
:retry
net use Z: \\@SRV@\win@N@ flashr /user:flashr >nul 2>&1 && goto go
set /a n+=1
if %n% GEQ 40 goto fail
ping -n 3 127.0.0.1 >nul
goto retry
:go
echo   Connected. Starting Windows Setup...
%ISO%\setup.exe
exit
:fail
echo.
echo   Could not reach the Flashr server. This PC's network card may need a driver.
echo   Type "exit" to restart.
cmd
