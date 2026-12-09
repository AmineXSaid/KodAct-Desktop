//! KodAct's release tool, run on the publisher's own computer (`scripts/release.sh` runs it):
//!
//!   kodact-release keygen [--key <file>]
//!       Makes the release key, once. The private half goes to <file> (default
//!       ~/.kodact/release-key, outside the repository: keep a backup, never commit it); the
//!       public half to assets/update_key.hex, which the app is built with.
//!
//!   kodact-release sign <KodAct-Setup-X.exe> --version X [--notes <text>] [--key <file>]
//!                       [--out <dir>] [--base <url>]
//!       Writes latest.json (the version, the setup's address on GitHub, its size and
//!       SHA-256) and latest.json.sig (its Ed25519 signature) into <dir> (default
//!       target/installer), for the release's assets. --base is where the setup is
//!       downloaded from (default this repository's releases, `<base>/v<X>/<setup>`). The app installs nothing whose
//!       latest.json this key didn't sign (`src/update.rs`).
//!
//!   kodact-release winget <KodAct-Setup-X.exe> --version X [--notes <text>] [--out <dir>]
//!                         [--base <url>]
//!       Writes the release's winget manifests (version, installer, en-US locale) into
//!       <dir>/manifests/k/KodAct/KodAct/X (default target/installer/winget), as the
//!       microsoft/winget-pkgs repository lays them out; `scripts/winget.sh` submits them.

use std::path::{Path, PathBuf};

use ring::signature::{Ed25519KeyPair, KeyPair};

/// Where a release's setup is downloaded from; `src/update.rs` reads latest.json beside it.
const DOWNLOADS: &str = "https://github.com/AmineXSaid/KodAct-Desktop/releases/download";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let key = value("--key").map(PathBuf::from).unwrap_or_else(default_key);
    let done = match args.first().map(String::as_str) {
        Some("keygen") => keygen(&key),
        Some("sign") => match (args.get(1), value("--version")) {
            (Some(setup), Some(version)) if !setup.starts_with("--") => sign(
                Path::new(setup),
                &version,
                &value("--notes").unwrap_or_default(),
                &key,
                &value("--out").map(PathBuf::from).unwrap_or_else(|| "target/installer".into()),
                &value("--base").unwrap_or_else(|| DOWNLOADS.into()),
            ),
            _ => Err("usage: kodact-release sign <setup.exe> --version X [--notes ...]".into()),
        },
        Some("winget") => match (args.get(1), value("--version")) {
            (Some(setup), Some(version)) if !setup.starts_with("--") => winget(
                Path::new(setup),
                &version,
                &value("--notes").unwrap_or_default(),
                &value("--out")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| "target/installer/winget".into()),
                &value("--base").unwrap_or_else(|| DOWNLOADS.into()),
            ),
            _ => Err("usage: kodact-release winget <setup.exe> --version X [--notes ...]".into()),
        },
        _ => Err("usage: kodact-release keygen | sign | winget <setup.exe> --version X".into()),
    };
    if let Err(e) = done {
        eprintln!("kodact-release: {e}");
        std::process::exit(1);
    }
}

fn default_key() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".kodact").join("release-key")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    s.len().is_multiple_of(2)
        .then(|| {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
                .collect()
        })
        .flatten()
}

fn keygen(key: &Path) -> Result<(), String> {
    if key.exists() {
        return Err(format!(
            "{} already exists: a new key would make every installed KodAct refuse your updates. \
             Move it away first only if you mean that.",
            key.display()
        ));
    }
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).map_err(|_| "couldn't make a key")?;
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).map_err(|_| "couldn't read the key")?;
    if let Some(dir) = key.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(key, hex(pkcs8.as_ref())).map_err(|e| format!("{}: {e}", key.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(key, std::fs::Permissions::from_mode(0o600));
    }
    let public = hex(pair.public_key().as_ref());
    std::fs::write("assets/update_key.hex", format!("{public}\n"))
        .map_err(|e| format!("assets/update_key.hex (run this from the repository): {e}"))?;
    println!("The release key is in {} (private: back it up somewhere safe, never commit it).", key.display());
    println!("Its public half is in assets/update_key.hex: commit that, and builds from now on can update.");
    Ok(())
}

fn sign(
    setup: &Path,
    version: &str,
    notes: &str,
    key: &Path,
    out: &Path,
    base: &str,
) -> Result<(), String> {
    let text = std::fs::read_to_string(key)
        .map_err(|e| format!("{}: {e} (run `kodact-release keygen` once)", key.display()))?;
    let pkcs8 = unhex(text.trim()).ok_or("the release key isn't hex")?;
    let pair = Ed25519KeyPair::from_pkcs8(&pkcs8).map_err(|_| "the release key doesn't read")?;
    let built_in = std::fs::read_to_string("assets/update_key.hex").unwrap_or_default();
    if built_in.trim() != hex(pair.public_key().as_ref()) {
        return Err("assets/update_key.hex isn't this key's public half: the app would refuse this release".into());
    }
    let bytes = std::fs::read(setup).map_err(|e| format!("{}: {e}", setup.display()))?;
    let name = setup.file_name().and_then(|n| n.to_str()).ok_or("the setup's name isn't text")?;
    let json = serde_json::to_string_pretty(&serde_json::json!({
        "version": version.trim_start_matches('v'),
        "notes": notes,
        "url": format!("{}/v{}/{name}", base.trim_end_matches('/'), version.trim_start_matches('v')),
        "sha256": hex(ring::digest::digest(&ring::digest::SHA256, &bytes).as_ref()),
        "size": bytes.len(),
    }))
    .map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    std::fs::write(out.join("latest.json"), &json).map_err(|e| e.to_string())?;
    std::fs::write(out.join("latest.json.sig"), hex(pair.sign(json.as_bytes()).as_ref()))
        .map_err(|e| e.to_string())?;
    println!("{}", out.join("latest.json").display());
    println!("{}", out.join("latest.json.sig").display());
    Ok(())
}

/// winget's name for KodAct, and the Apps & features key the setup writes
/// (`installer/setup/system.rs`), which is how winget sees it installed.
const PACKAGE: &str = "KodAct.KodAct";
const PRODUCT_CODE: &str = "KodAct";
const MANIFEST_VERSION: &str = "1.9.0";
/// The setup's exit code when KodAct is open (`installer/setup/main.rs`).
const IN_USE_EXIT: i32 = 2;

fn winget(setup: &Path, version: &str, notes: &str, out: &Path, base: &str) -> Result<(), String> {
    let bytes = std::fs::read(setup).map_err(|e| format!("{}: {e}", setup.display()))?;
    let name = setup.file_name().and_then(|n| n.to_str()).ok_or("the setup's name isn't text")?;
    let version = version.trim_start_matches('v');
    let url = format!("{}/v{version}/{name}", base.trim_end_matches('/'));
    let sha = hex(ring::digest::digest(&ring::digest::SHA256, &bytes).as_ref()).to_uppercase();
    let dir = out.join("manifests/k/KodAct/KodAct").join(version);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (file, text) in manifests(version, &url, &sha, notes) {
        let path = dir.join(file);
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}", path.display());
    }
    Ok(())
}

/// The three files of one winget release: (file name, YAML).
fn manifests(version: &str, url: &str, sha256: &str, notes: &str) -> Vec<(String, String)> {
    let head = |kind: &str| {
        format!(
            "# yaml-language-server: $schema=https://aka.ms/winget-manifest.{kind}.{MANIFEST_VERSION}.schema.json\n\n\
             PackageIdentifier: {PACKAGE}\nPackageVersion: {version}\n"
        )
    };
    let tail = |kind: &str| format!("ManifestType: {kind}\nManifestVersion: {MANIFEST_VERSION}\n");
    let repo = DOWNLOADS.trim_end_matches("/releases/download");
    let notes = notes.trim();
    let notes = if notes.is_empty() {
        String::new()
    } else {
        // A block, so nothing in the notes can break the YAML.
        let body: String = notes.lines().map(|l| format!("  {l}\n")).collect();
        format!("ReleaseNotes: |-\n{body}")
    };
    vec![
        (
            format!("{PACKAGE}.yaml"),
            format!(
                "{}DefaultLocale: en-US\n{}",
                head("version"),
                tail("version")
            ),
        ),
        (
            format!("{PACKAGE}.installer.yaml"),
            format!(
                "{}InstallerType: exe
Scope: user
InstallModes:
- interactive
- silent
- silentWithProgress
InstallerSwitches:
  Silent: /S
  SilentWithProgress: /S
ExpectedReturnCodes:
- InstallerReturnCode: {IN_USE_EXIT}
  ReturnResponse: packageInUse
UpgradeBehavior: install
Commands:
- kodact
ProductCode: {PRODUCT_CODE}
AppsAndFeaturesEntries:
- DisplayName: KodAct
  Publisher: KodAct
  DisplayVersion: {version}
  ProductCode: {PRODUCT_CODE}
Installers:
- Architecture: x64
  InstallerUrl: {url}
  InstallerSha256: {sha256}
{}",
                head("installer"),
                tail("installer")
            ),
        ),
        (
            format!("{PACKAGE}.locale.en-US.yaml"),
            format!(
                "{}PackageLocale: en-US
Publisher: KodAct
PublisherUrl: {repo}
PublisherSupportUrl: {repo}/issues
PackageName: KodAct
PackageUrl: {repo}
License: Proprietary
ShortDescription: The desktop app for the KodAct coding agent.
Description: KodAct runs coding agents in chats beside your project, with a terminal, documents and remote hosts (WSL, SSH, containers).
Moniker: kodact
Tags:
- ai
- coding-agent
- developer-tools
ReleaseNotesUrl: {repo}/releases/tag/v{version}
{notes}{}",
                head("defaultLocale"),
                tail("defaultLocale")
            ),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winget_manifests_name_the_release_and_hold_the_notes_safely() {
        let m = manifests("0.2.0", "https://x/v0.2.0/KodAct-Setup-0.2.0.exe", "AB12", "Faster: \"quoted\"\n# not a comment");
        assert_eq!(m.len(), 3);
        assert_eq!(m[0].0, "KodAct.KodAct.yaml");
        let installer = &m[1].1;
        assert!(installer.contains("PackageVersion: 0.2.0\n"));
        assert!(installer.contains("InstallerSha256: AB12\n"));
        assert!(installer.contains("Silent: /S\n"));
        assert!(installer.contains("ManifestType: installer\nManifestVersion: 1.9.0\n"));
        let locale = &m[2].1;
        assert!(locale.contains("ReleaseNotes: |-\n  Faster: \"quoted\"\n  # not a comment\n"));
        assert!(locale.contains("releases/tag/v0.2.0"));
        assert!(!manifests("1", "u", "s", "  ")[2].1.contains("ReleaseNotes:"));
    }
}
