@echo off
rem Joins the parts into KodAct-Setup-0.1.0.exe and shows its SHA-256.
cd /d "%~dp0"
copy /b KodAct-Setup-0.1.0.exe.00+KodAct-Setup-0.1.0.exe.01+KodAct-Setup-0.1.0.exe.02+KodAct-Setup-0.1.0.exe.03+KodAct-Setup-0.1.0.exe.04+KodAct-Setup-0.1.0.exe.05 KodAct-Setup-0.1.0.exe >nul
certutil -hashfile KodAct-Setup-0.1.0.exe SHA256
echo Expected: bc9bae99f143d9b62686b22fa56eeea132caa08df2bf0397a585321ad514d498
pause
