#!/bin/bash
# The C++ tests that need no window: image decoding (with damaged files), page fits, zoom, the long strip, the grid of covers.
# Needs cmake, ninja, a C++ compiler, libjpeg-turbo8-dev, libpng-dev and libdav1d-dev.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/compiler-cache.sh
cmake -S app/suwayomi/tests -B build/cpp-tests -G Ninja -DCMAKE_BUILD_TYPE=RelWithDebInfo > /dev/null
cmake --build build/cpp-tests
build/cpp-tests/tests "$@"
