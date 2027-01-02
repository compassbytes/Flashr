@echo off
rem Updates in the FlashrNet menu: puts updates.ps1 in the Windows that is on this PC already. That gets the drivers and BIOS itself, once it runs.
rem Starts in the Windows PE of a Windows ISO: no PowerShell there, and no network needed. The script for Windows is next to this file.
set F=%~dp0
title Flashr updates
color f1
echo.
echo   Flashr - @NAME@
echo.
set S=%SystemRoot%\System32
rem From a stick the Windows PE is ready already, and wpeinit would run the answer file that started this once more
if /i "%F%"=="%S%\" wpeinit
set OK=
call :all
if defined OK goto good
rem A locked disk has a letter, but nothing in it can be read
if not exist %S%\manage-bde.exe goto none
for %%d in (C D E F G H I J K L M N O P Q R S T U V W) do if not exist %%d:\ call :unlock %%d
call :all
if defined OK goto good
:none
echo   No Windows 10 or 11 found that can get updates. Is the disk locked with BitLocker? Then the recovery key is needed.
echo   Nothing was changed.
:stop
echo.
echo   Press a key to restart this PC.
pause >nul
goto restart
:good
echo.
echo   Ready. This PC restarts now. Windows then gets its updates by itself, this needs internet.
echo   Keep the charger connected. A BIOS update installs at the restart after that.
ping -n 8 127.0.0.1 >nul
:restart
wpeutil reboot
rem On a stick Windows Setup is waiting behind this
ping -n 120 127.0.0.1 >nul
exit

:all
for %%d in (C D E F G H I J K L M N O P Q R S T U V W) do if exist %%d:\Windows\System32\config\SYSTEM if exist %%d:\Windows\explorer.exe call :put %%d
exit /b

:unlock
%S%\manage-bde.exe -protectors -get %1: -type recoverypassword >nul 2>&1 || exit /b
echo   Disk %1: is locked with BitLocker. Your recovery key is at aka.ms/myrecoverykey, look for this ID:
%S%\manage-bde.exe -protectors -get %1: -type recoverypassword | find "{"
:again
set KEY=
echo.
set /p KEY=  Recovery key (48 digits with dashes), or only Enter to skip: 
if not defined KEY exit /b
%S%\manage-bde.exe -unlock %1: -recoverypassword "%KEY%" >nul 2>&1 && exit /b
echo   That key does not fit.
goto again

:put
rem Shut down with fast startup: Windows would go on with its old memory and never see the change
set H=
if not exist %1:\hiberfil.sys goto awake
rem Windows lets nobody read this file, also not from here
%S%\icacls.exe %1:\hiberfil.sys /grant *S-1-5-18:F >nul 2>&1 || %S%\takeown.exe /f %1:\hiberfil.sys >nul 2>&1 && %S%\icacls.exe %1:\hiberfil.sys /grant *S-1-5-18:F >nul 2>&1
2>nul (set /p H=<%1:\hiberfil.sys)
if defined H set H=%H:~0,4%
rem Still not readable: then better safe
2>nul ((call ) <%1:\hiberfil.sys) || set H=HIBR
if /i "%H%"=="HIBR" goto asleep
:awake
set T=%1:\Windows\flashr-updates
del /f /q %T%.ps1 %T%.txt %T%.log >nul 2>&1
copy /y "%F%flashr-updates.ps1" %T%.ps1 >nul || goto bad
reg load HKLM\flashr %1:\Windows\System32\config\SYSTEM >nul 2>&1 || goto bad
set C=
for /f "tokens=3" %%c in ('reg query HKLM\flashr\Select /v Default') do set /a C=%%c
if not defined C goto unload
set K=HKLM\flashr\ControlSet00%C%\Services\FlashrUpdates
reg query HKLM\flashr\ControlSet00%C%\Services >nul 2>&1 || goto unload
rem From an earlier time it can still be marked as removed: Windows would throw it away at its start
reg delete %K% /f >nul 2>&1
reg add %K% /v Type /t REG_DWORD /d 16 /f >nul && reg add %K% /v Start /t REG_DWORD /d 2 /f >nul && reg add %K% /v ErrorControl /t REG_DWORD /d 0 /f >nul && reg add %K% /v ObjectName /d LocalSystem /f >nul && reg add %K% /v ImagePath /t REG_EXPAND_SZ /d "%%SystemRoot%%\System32\cmd.exe /c start \"\" /b powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File %%SystemRoot%%\flashr-updates.ps1 -What @WHAT@" /f >nul && set OK=1
:unload
reg unload HKLM\flashr >nul 2>&1
if defined OK echo   Found Windows on disk %1:, the updates are ready to start.
exit /b
:bad
echo   Windows on disk %1: cannot be changed.
exit /b
:asleep
echo   Windows on disk %1: is asleep or was shut down with fast startup.
echo   Flashr has to shut it down for real. Programs that were still open lose work that was not saved.
set YES=
set /p YES=  Type Y to go on, or only Enter to leave this PC as it is: 
if /i not "%YES%"=="Y" exit /b
del /f /q /a %1:\hiberfil.sys >nul 2>&1
if exist %1:\hiberfil.sys goto bad
goto awake
