#!/usr/bin/env bash
# Lists a KodAct release in winget (`winget install KodAct.KodAct`), free:
# opens a pull request with its manifests on microsoft/winget-pkgs, from a fork
# in your GitHub account. Microsoft's bots check the setup installs and
# uninstalls silently; a moderator merges it, usually within a few days.
#
#   scripts/winget.sh
#
# Run after scripts/release.sh (it writes the manifests, and the setup must
# already be downloadable from the GitHub release), on your own computer with
# `gh` signed in. The first time, sign Microsoft's CLA when its bot asks on the
# pull request. Later releases are the same command.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
cd "$here"
version="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
rel="manifests/k/KodAct/KodAct/$version"
src="$here/target/installer/winget/$rel"
if [ ! -d "$src" ]; then
  echo "No winget manifests for $version: run scripts/release.sh first." >&2
  exit 1
fi
if ! gh release view "v$version" >/dev/null 2>&1; then
  echo "v$version isn't released on GitHub: winget downloads the setup from there." >&2
  exit 1
fi

user="$(gh api user --jq .login)"
gh repo fork microsoft/winget-pkgs --clone=false >/dev/null 2>&1 || true
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
# winget-pkgs is huge: only KodAct's folder is checked out.
git clone --quiet --depth 1 --filter=blob:none --sparse "https://github.com/$user/winget-pkgs" "$work"
cd "$work"
git sparse-checkout set manifests/k/KodAct
git fetch --quiet --depth 1 https://github.com/microsoft/winget-pkgs master
branch="kodact-$version"
git checkout --quiet -b "$branch" FETCH_HEAD
mkdir -p "$rel"
cp "$src"/*.yaml "$rel/"
git add "$rel"
title="New version: KodAct.KodAct version $version"
git commit --quiet -m "$title"
git push --quiet --force origin "$branch"
gh pr create --repo microsoft/winget-pkgs --head "$user:$branch" --title "$title" \
  --body "Manifests for KodAct $version, made by KodAct's release tool (\`kodact-release winget\`)."
echo "Opened the winget pull request for $version."
