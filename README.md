# KodAct 0.1.0 (Signal): Windows installer

The desktop app (`claude/loving-ritchie-xaldg3` at 058f0ae) with KodAct CLI built
from AmineXSaid/KodAct `main` (9ac60ed). Per-user install, no administrator rights;
the KodAct CLI goes on PATH; includes the design library, Python for the document
tools, and LibreOffice.

GitHub takes no file over 100 MB, so the installer is split into parts.

1. Download this branch as a zip (Code, Download ZIP) and unzip it.
2. Double-click `join.cmd`. It writes `KodAct-Setup-0.1.0.exe` and prints its SHA-256.
3. Check it matches `bc9bae99f143d9b62686b22fa56eeea132caa08df2bf0397a585321ad514d498`, then run the installer.
