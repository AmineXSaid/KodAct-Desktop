@echo off
cd /d "%~dp0"
copy /b KodAct-Setup-0.1.0.exe.part00+KodAct-Setup-0.1.0.exe.part01+KodAct-Setup-0.1.0.exe.part02+KodAct-Setup-0.1.0.exe.part03+KodAct-Setup-0.1.0.exe.part04+KodAct-Setup-0.1.0.exe.part05 KodAct-Setup-0.1.0.exe >nul
powershell -NoProfile -Command "if ((Get-FileHash KodAct-Setup-0.1.0.exe).Hash -eq '6605FDFA5CEEDC84049E7C584EFEFE89F8667FC64DE71400FFB40CFF0D55E474') { Write-Host OK: KodAct-Setup-0.1.0.exe is ready } else { Write-Host BAD: the joined file does not match; download the parts again }"
pause
