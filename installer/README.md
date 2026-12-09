# Windows installer

`installer/build.sh` cross-compiles the desktop app, KodAct CLI and KodAct's
setup for Windows (MinGW, `x86_64-pc-windows-gnu`), stages the install folder,
and appends it to the setup (`pack.py`):
`target/installer/KodAct-Setup-<version>.exe`, a 64-bit per-user installer (no
administrator rights, no UAC prompt), with its `.sha256`.

The setup (`installer/setup`, the `kodact-setup` binary) is KodAct's own dark
window, in GPUI like the app: the mark on a burgundy glow and the author's
handwritten signature (`setup/signature.png`, Pinyon Script, OFL), where to install,
four choices (LibreOffice, `kodact` on PATH, every nudge, a desktop shortcut),
then each part as it unpacks with one progress bar, then done or what went
wrong with Try again. What it installs is a zip (LZMA) after the .exe, then its
length and `KODACTPK` (`setup/payload.rs`); the .exe without it is
`Uninstall.exe`. It writes the same registry keys as the NSIS installer did, so
it updates an install that one made. Run without a payload (a development
build) it plays an install back; `KODACT_SETUP_SCREEN=welcome|working|done|failed|uninstall`
holds a screen, for screenshots. `kodact.nsi` is the previous installer, kept
for reference.

| Installed | Where |
|---|---|
| The desktop app | `%LOCALAPPDATA%\Programs\KodAct\KodAct.exe` |
| KodAct CLI | `%LOCALAPPDATA%\Programs\KodAct\bin\kodact.exe` (the app finds it there) |
| Design library | `%LOCALAPPDATA%\Programs\KodAct\design-library\` (`design-library/`, its media fetched by `scripts/sync_open_design.py media`) |
| Document tools | `%LOCALAPPDATA%\Programs\KodAct\python\` (python.org's embeddable Python, pinned by hash, with the document libraries `src/doc_tools.rs` pins; staged by `installer/stage_python.sh`) |
| LibreOffice | `%LOCALAPPDATA%\Programs\KodAct\libreoffice\` (The Document Foundation's 26.8.3 MSI, pinned by hash, unpacked by `installer/stage_libreoffice.sh`, trimmed to English, French, Arabic, German and Spanish), so Word, PowerPoint and Excel files show as they print; `KODACT_NO_LIBREOFFICE=1` leaves it out |
| Shortcuts | Start menu; desktop (optional) |
| `kodact` on PATH | the user's PATH (optional, on by default) |
| Uninstaller | `Uninstall.exe`, listed in Apps & features |

`KodAct-Setup.exe /S` installs silently (all options on);
`Uninstall.exe --uninstall /S` removes everything, including the PATH entry it
added. An entry that was
already on PATH stays.

Needs `rustup target add x86_64-pc-windows-gnu`, `gcc-mingw-w64-x86-64`,
`msitools` (LibreOffice) and Python 3.11+ (the design library's media is fetched once, then
cached). `KODACT_DIR` points at a KodAct CLI checkout (default `../kodact`; its `main`
has the mid-turn steering protocol the app uses); the script stops on a
checkout without it.

## winget (free)

Each release can be listed in winget, so people install and upgrade with
`winget install KodAct.KodAct` / `winget upgrade KodAct.KodAct`. `scripts/release.sh` writes
the release's manifests (`kodact-release winget`) into `target/installer/winget/`;
`scripts/winget.sh` then opens a pull request with them on `microsoft/winget-pkgs` from a fork
in your account. Microsoft's checks install and uninstall the setup silently (`/S`); a
moderator merges it, usually within a few days. The first time, sign the CLA when its bot
asks. winget knows KodAct is installed by its Apps & features entry (`ProductCode: KodAct`),
and the setup exits 2 when KodAct is open, which winget reports as "close it first".

## Updates (free: GitHub Releases, no server)

Installed KodActs update themselves (`src/update.rs`). Each GitHub release carries the
setup, `latest.json` (version, notes, the setup's address, size and SHA-256) and
`latest.json.sig`, an Ed25519 signature by the release key. KodAct checks a little after
launch and every six hours, downloads a newer setup in the background, and installs it
only if the signature matches the key it was built with and the download matches the
checksum. It installs when you press Restart, or when you quit; the setup runs as
`KodAct-Setup.exe --update --dir <folder> --wait <pid> [--no-launch]`, keeps the choices
made at install, and reopens KodAct (not after a quit). The next launch says how it went.

Once, on your own computer:

    cargo run --bin kodact-release -- keygen      # private key: ~/.kodact/release-key
    git add assets/update_key.hex && git commit   # its public half, built into the app

Back up `~/.kodact/release-key` and never commit it: lose it and installed KodActs can't
take your updates; leak it and someone else could sign one. Then, for each release, bump
`version` in Cargo.toml and run `scripts/release.sh "What changed"` (needs `gh` signed in).
A build with an empty `assets/update_key.hex` never checks for updates.
