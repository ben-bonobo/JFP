#!/bin/sh
# Downloads the pinned libmpv build into engine/, for cross-compiling to Windows.
set -eu
cd "$(dirname "$0")/.."
. ./scripts/engine.lock
mkdir -p engine
curl -fsSL -o engine/libmpv.zip "$url"
echo "$sha256  engine/libmpv.zip" | sha256sum -c -
unzip -oq engine/libmpv.zip libmpv-2.dll -d engine
echo "Engine ready: engine/libmpv-2.dll"
