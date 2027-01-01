#!/usr/bin/env bash
# Point the Scoop and winget manifests at a published release: ./scripts/bump-packages.sh 0.3.0
# Reads the checksums from the release itself, so run it after CI has published that version.
set -euo pipefail
version="${1:?usage: bump-packages.sh <version>}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "not a version: $version" >&2; exit 1; }
cd "$(dirname "$0")/.."
api="https://api.github.com/repos/ben-bonobo/JFP/releases/tags/v$version"
release="$(curl -fsSL -H 'Accept: application/vnd.github+json' "$api")"
digest() { jq -r --arg n "$1" '.assets[] | select(.name == $n) | .digest | sub("^sha256:"; "")' <<<"$release"; }
exe="$(digest JFP.exe)"; setup="$(digest JFP-Setup.exe)"
[[ ${#exe} == 64 && ${#setup} == 64 ]] || { echo "v$version has no JFP.exe or JFP-Setup.exe checksum yet" >&2; exit 1; }
date="$(jq -r '.published_at[:10]' <<<"$release")"
old="$(jq -r .version bucket/jfp.json)"

jq --indent 4 --arg v "$version" --arg h "$exe" \
  '.version = $v | .architecture."64bit".url = "https://github.com/ben-bonobo/JFP/releases/download/v\($v)/JFP.exe" | .architecture."64bit".hash = $h' \
  bucket/jfp.json > bucket/jfp.json.tmp && mv bucket/jfp.json.tmp bucket/jfp.json

upper="$(tr a-f A-F <<<"$setup")"
for f in packaging/winget/*.yaml; do
  sed -i -e "s/^PackageVersion: .*/PackageVersion: $version/" \
    -e "s#download/v$old/#download/v$version/#" \
    -e "s/^\(\s*InstallerSha256:\) .*/\1 $upper/" \
    -e "s/^ReleaseDate: .*/ReleaseDate: $date/" \
    -e "s#releases/tag/v$old#releases/tag/v$version#" "$f"
done
echo "Scoop and winget now point at v$version."
