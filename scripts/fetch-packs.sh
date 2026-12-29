#!/bin/sh
# Gets the packages that the opponents' bodies are made from (75 MB, CC0 1.0,
# see THIRD-PARTY.md) and puts them into assets/packs.
set -eu

version=1.0.0
digest=634049bdbd784b1ab25952cafa18870f61041f353248db07183f216cd3b7eb8f
url=https://github.com/jCzachor6/bevy-human/releases/download/v$version/bevy-human-packs-$version.zip

cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

curl -fL --proto '=https' -o "$work/packs.zip" "$url"
# macOS may have only the second.
if command -v sha256sum >/dev/null; then sum=sha256sum; else sum="shasum -a 256"; fi
echo "$digest  $work/packs.zip" | $sum -c -
unzip -q "$work/packs.zip" -d "$work"
mkdir -p assets/packs
# Only the revisions that assets/humans/*.human.json name.
for pack in human.core/hm08-v1 human.motion/people-v1 human.wardrobe/sewn-hm08-v4 ual.core/desktop-ual1-v3; do
    mkdir -p "assets/packs/$pack"
    cp -R "$work/packs/$pack/." "assets/packs/$pack/"
done
cp "$work/LICENSE-ASSETS.md" assets/packs/
echo "assets/packs is ready"
