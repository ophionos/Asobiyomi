# Sourced by what compiles for a PC. With sccache installed (Ubuntu: apt install sccache), code that was compiled before comes from its cache,
# also in another folder of build results or after a fresh clone. It goes by content, so a change is never missed. ASOBI_CACHE=no does without.
if [ "${ASOBI_CACHE:-yes}" != no ] && command -v sccache > /dev/null; then
    # Without sccache's shortcut past the preprocessor: with it, 0.7.7 leaves out the list of headers that ninja needs, and a changed header
    # is then missed (#86). The helper process decides that, so ours has a port of its own: one that runs already may have it on.
    export SCCACHE_DIRECT=false SCCACHE_SERVER_PORT="${SCCACHE_SERVER_PORT:-4286}"
    # Its helper process. If ninja's first compiler call started it, ninja would wait for it to end, which it never does.
    # Fails when it runs already, which is fine.
    timeout 30 sccache --start-server > /dev/null 2>&1 < /dev/null || true
    export RUSTC_WRAPPER="${RUSTC_WRAPPER:-sccache}"
    export CMAKE_C_COMPILER_LAUNCHER="${CMAKE_C_COMPILER_LAUNCHER:-sccache}" CMAKE_CXX_COMPILER_LAUNCHER="${CMAKE_CXX_COMPILER_LAUNCHER:-sccache}"
fi
