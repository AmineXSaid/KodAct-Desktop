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
        _ => Err("usage: kodact-release keygen | sign <setup.exe> --version X".into()),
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
