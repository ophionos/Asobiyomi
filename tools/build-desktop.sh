#!/usr/bin/env bash
# Builds the app for this Linux PC: build/desktop/asobiyomi. Needs cargo, cmake, ninja, a C++ compiler, and the X11, OpenGL
# and D-Bus headers that .github/workflows/pc.yml installs. Start it from its own folder, where its resources are.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/compiler-cache.sh
cargo build --release --locked -p asobi-core
cmake -S app -B build/desktop -G Ninja -DCMAKE_BUILD_TYPE=Release -DASOBI_CORE="$PWD/target/release/libasobi_core.a"
# What was built without a list of its headers is built again (#86): ninja would not see that one of them changed.
(cd build/desktop && ninja -t deps 2> /dev/null | sed -n 's/: #deps 0,.*//p' | xargs -r rm -f)
cmake --build build/desktop
