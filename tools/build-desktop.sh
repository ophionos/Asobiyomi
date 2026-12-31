#!/usr/bin/env bash
# Builds the app for this Linux PC: build/desktop/asobiyomi. Needs cargo, cmake, ninja, a C++ compiler, and the X11, OpenGL
# and D-Bus headers that .github/workflows/pc.yml installs. Start it from its own folder, where its resources are.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/compiler-cache.sh
cargo build --release --locked -p asobi-core
cmake -S app -B build/desktop -G Ninja -DCMAKE_BUILD_TYPE=Release -DASOBI_CORE="$PWD/target/release/libasobi_core.a"
cmake --build build/desktop
