#!/usr/bin/env bash
# Publishes a KodAct release on GitHub, free: no server of KodAct's own.
#
#   scripts/release.sh "What changed, in a line or two"
#
# Run on your own computer, from the repository, with `gh` signed in. Once,
# before the first release: `cargo run --bin kodact-release -- keygen`, then
# commit assets/update_key.hex (the private key stays in ~/.kodact/release-key).
#
# It builds the setup for the version in Cargo.toml (installer/build.sh), signs
# its latest.json with the release key, and makes the GitHub release v<version>
# with the setup, latest.json and latest.json.sig. Installed KodActs see it
# within a few hours (src/update.rs). Bump the version in Cargo.toml first.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
cd "$here"
notes="${1:-}"
version="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"

if [ -z "$(tr -d '[:space:]' < assets/update_key.hex)" ]; then
  echo "No release key yet: run  cargo run --bin kodact-release -- keygen  and commit assets/update_key.hex." >&2
  exit 1
fi
if gh release view "v$version" >/dev/null 2>&1; then
  echo "v$version is already released: bump the version in Cargo.toml." >&2
  exit 1
fi

setup="$(installer/build.sh | tail -1)"
cargo run --quiet --bin kodact-release -- sign "$setup" --version "$version" --notes "$notes" --out target/installer
cargo run --quiet --bin kodact-release -- winget "$setup" --version "$version" --notes "$notes" --out target/installer/winget
gh release create "v$version" "$setup" target/installer/latest.json target/installer/latest.json.sig \
  --title "KodAct $version" --notes "${notes:-KodAct $version}"
echo "Released v$version. To list it in winget: scripts/winget.sh"
