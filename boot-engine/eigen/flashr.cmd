@echo off
title Flashr
echo Starting Windows Setup from the Flashr stick...
wpeinit
set n=0
:zoek
for %%d in (C D E F G H I J K L M N O P Q R S T U V W Y Z) do if exist "%%d:\windows\@MAP@\sources\install.*" (
  start /wait "" "%%d:\windows\@MAP@\setup.exe"
  exit /b
)
set /a n+=1
if %n% lss 20 (
  ping -n 3 127.0.0.1 >nul
  goto zoek
)
echo The Windows files were not found on the stick.
cmd /k
