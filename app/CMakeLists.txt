# The app: C++ screens (src/) on the Rust core (crates/asobi-core), for a Linux desktop and for the Switch.
# Use tools/build-desktop.sh or switch/build.sh: they build the core first and pass its place in ASOBI_CORE.
cmake_minimum_required(VERSION 3.24)
file(STRINGS ${CMAKE_CURRENT_SOURCE_DIR}/../crates/asobi-core/Cargo.toml VERSION_LINE REGEX "^version = ")
string(REGEX REPLACE "^version = \"(.*)\"$" "\\1" APP_VERSION "${VERSION_LINE}")
project(asobiyomi VERSION ${APP_VERSION} LANGUAGES C CXX)

set(ASOBI_CORE "" CACHE FILEPATH "The core, built by cargo as a static library")
option(ASOBI_OPENGL "Switch: draw with OpenGL instead of deko3d" OFF)
if(NOT EXISTS "${ASOBI_CORE}")
    message(FATAL_ERROR "ASOBI_CORE must name the core's .a file")
endif()
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS ON)

# ---- borealis, at a fixed commit. Its own CMake files want to be the main project, so what they set is set here. ----
if(NINTENDO_SWITCH)
    set(PLATFORM_SWITCH ON)
    if(ASOBI_OPENGL)
        set(USE_GLFW ON)
    else()
        set(USE_DEKO3D ON)
        set(BOREALIS_USE_DEKO3D ON)
    endif()
    set(BOREALIS_SUBMODULES "")
else()
    set(PLATFORM_DESKTOP ON)
    set(USE_GLFW ON)
    set(GLFW_BUILD_WAYLAND OFF CACHE BOOL "" FORCE)
    set(BOREALIS_SUBMODULES library/lib/extern/glfw)
endif()
set(BRLS_UNITY_BUILD OFF)
if(USE_GLFW)
    add_compile_definitions(__GLFW__)
endif()
include(FetchContent)
FetchContent_Declare(borealis
    GIT_REPOSITORY https://github.com/xfangfang/borealis.git
    GIT_TAG 8eb473b0fe179c4987152b6748ab4365968d9b10
    GIT_SUBMODULES "${BOREALIS_SUBMODULES}"
    # Two files are under the GPL, which we don't use (D20). replacements/ has ours.
    PATCH_COMMAND ${CMAKE_COMMAND} -E rm -f library/lib/core/notification_manager.cpp
        library/include/borealis/core/notification_manager.hpp
    # Joined letters, and text from the right.
        COMMAND ${CMAKE_COMMAND} -P ${CMAKE_CURRENT_SOURCE_DIR}/text/patch.cmake
    SOURCE_SUBDIR library)
if(NINTENDO_SWITCH)
    # pkg-config doesn't name this folder: it takes it for one the compiler knows.
    include_directories(SYSTEM ${DEVKITPRO}/portlibs/switch/include)
endif()
FetchContent_MakeAvailable(borealis)
target_include_directories(borealis PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/replacements)
# When the commit changes, new files may have come with another licence.
file(GLOB_RECURSE BOREALIS_FILES ${borealis_SOURCE_DIR}/library/lib/core/* ${borealis_SOURCE_DIR}/library/lib/views/*
    ${borealis_SOURCE_DIR}/library/lib/platforms/* ${borealis_SOURCE_DIR}/library/include/borealis/*)
foreach(FILE ${BOREALIS_FILES})
    file(STRINGS ${FILE} GPL REGEX "GNU (Lesser |Affero )?General Public License" LIMIT_COUNT 1)
    if(GPL)
        message(FATAL_ERROR "under the GPL: ${FILE}")
    endif()
endforeach()
if(USE_DEKO3D)
    # borealis's deko3d part includes it, and devkitPro's image doesn't have it. Headers only.
    FetchContent_Declare(glm
        GIT_REPOSITORY https://github.com/g-truc/glm.git
        GIT_TAG 8d1fd52e5ab5590e2c81768ace50c72bae28f2ed # 1.0.3
        SOURCE_SUBDIR none)
    FetchContent_MakeAvailable(glm)
    target_include_directories(borealis PRIVATE ${glm_SOURCE_DIR})
endif()

# ---- What the app reads at run time. Only named files from borealis: its demo has Nintendo's fonts in it. ----
set(RESOURCES ${CMAKE_CURRENT_BINARY_DIR}/resources)
set(LICENCES ${CMAKE_CURRENT_BINARY_DIR}/licences.txt)
file(READ ../CREDITS.md CREDITS_TEXT)
file(READ ../LICENSE LICENCE_TEXT)
file(WRITE ${LICENCES} "${CREDITS_TEXT}\n\n${LICENCE_TEXT}")
file(GLOB_RECURSE RESOURCE_FILES CONFIGURE_DEPENDS ${CMAKE_CURRENT_SOURCE_DIR}/resources/*)
set(PREPARE_RESOURCES
    COMMAND ${CMAKE_COMMAND} -E rm -rf ${RESOURCES}
    COMMAND ${CMAKE_COMMAND} -E copy_directory ${CMAKE_CURRENT_SOURCE_DIR}/resources ${RESOURCES}
    COMMAND ${CMAKE_COMMAND} -E copy_directory ${borealis_SOURCE_DIR}/resources/material ${RESOURCES}/material
    COMMAND ${CMAKE_COMMAND} -E copy ${CMAKE_CURRENT_SOURCE_DIR}/suwayomi/tests/images/alpha-p1.jpg ${RESOURCES}/test-page.jpg
    COMMAND ${CMAKE_COMMAND} -E copy ${CMAKE_CURRENT_SOURCE_DIR}/suwayomi/tests/images/page.avif ${RESOURCES}/test-page.avif
    COMMAND ${CMAKE_COMMAND} -E copy ${CMAKE_CURRENT_SOURCE_DIR}/suwayomi/tests/images/page.jxl ${RESOURCES}/test-page.jxl
    COMMAND ${CMAKE_COMMAND} -E copy ${CMAKE_CURRENT_SOURCE_DIR}/suwayomi/tests/images/beta-p1.png ${RESOURCES}/test-page.png
    COMMAND ${CMAKE_COMMAND} -E copy ${CMAKE_CURRENT_SOURCE_DIR}/suwayomi/tests/images/gamma-strip.webp ${RESOURCES}/test-strip.webp
    COMMAND ${CMAKE_COMMAND} -E copy ${LICENCES} ${RESOURCES}/licences.txt
    COMMAND ${CMAKE_COMMAND} -E copy_directory ${borealis_SOURCE_DIR}/resources/img/sys ${RESOURCES}/img/sys)
if(USE_DEKO3D)
    set(SHADERS ${borealis_SOURCE_DIR}/library/lib/extern/nanovg/deko3d/shaders)
    list(APPEND PREPARE_RESOURCES
        COMMAND ${CMAKE_COMMAND} -E make_directory ${RESOURCES}/shaders
        COMMAND ${NX_UAM_EXE} -s vert -o ${RESOURCES}/shaders/fill_vsh.dksh ${SHADERS}/fill_vsh.glsl
        COMMAND ${NX_UAM_EXE} -s frag -o ${RESOURCES}/shaders/fill_aa_fsh.dksh ${SHADERS}/fill_aa_fsh.glsl
        COMMAND ${NX_UAM_EXE} -s frag -o ${RESOURCES}/shaders/fill_fsh.dksh ${SHADERS}/fill_fsh.glsl)
endif()
add_custom_command(OUTPUT ${CMAKE_CURRENT_BINARY_DIR}/resources.stamp
    ${PREPARE_RESOURCES}
    COMMAND ${CMAKE_COMMAND} -E touch ${CMAKE_CURRENT_BINARY_DIR}/resources.stamp
    DEPENDS ${RESOURCE_FILES} VERBATIM)
add_custom_target(resources DEPENDS ${CMAKE_CURRENT_BINARY_DIR}/resources.stamp)

# ---- The app ----
include(suwayomi/images.cmake)
include(text/text.cmake)
file(GLOB SOURCES CONFIGURE_DEPENDS src/*.cpp src/ui/*.cpp src/screens/*.cpp)
list(APPEND SOURCES suwayomi/ui/CoverGrid.cpp suwayomi/ui/GridLayout.cpp suwayomi/ui/TextFit.cpp
    suwayomi/core/ReaderMath.cpp suwayomi/core/StripMath.cpp suwayomi/ui/reader/ReaderModel.cpp
    suwayomi/ui/reader/ReaderView.cpp suwayomi/ui/reader/StripModel.cpp suwayomi/ui/reader/StripCanvas.cpp)
if(NINTENDO_SWITCH)
    # tls_first.c must be the first file the linker sees (D10).
    list(PREPEND SOURCES ../switch/tls_first.c ../switch/nx.c ../switch/browser.c ../switch/chromium.c ../switch/startup.c ../switch/crash.c ../switch/sqlite_locks.c)
endif()
add_executable(asobiyomi ${SOURCES})
add_dependencies(asobiyomi resources)
target_compile_options(asobiyomi PRIVATE -Wall -Wextra)
target_compile_definitions(asobiyomi PRIVATE APP_VERSION="${APP_VERSION}")
# Not our code, so not our warnings.
target_include_directories(asobiyomi SYSTEM PRIVATE $<TARGET_PROPERTY:borealis,INTERFACE_INCLUDE_DIRECTORIES>)
target_link_libraries(asobiyomi PRIVATE borealis images text ${ASOBI_CORE})
set_property(TARGET asobiyomi APPEND PROPERTY LINK_DEPENDS ${ASOBI_CORE})

if(NINTENDO_SWITCH)
    # switch/curl.sh and switch/mbedtls.sh built them.
    target_link_libraries(asobiyomi PRIVATE ${ASOBI_CURL} ${ASOBI_MBEDTLS}/libmbedtls.a ${ASOBI_MBEDTLS}/libmbedx509.a
        ${ASOBI_MBEDTLS}/libmbedcrypto.a z nx)
    # Every thread gets the thread pointer that Rust reads (nx.c). Giving up leaves a report (crash.c).
    target_link_options(asobiyomi PRIVATE -Wl,--wrap=pthread_create,--wrap=threadClose,--wrap=abort)
    find_package(Python3 REQUIRED COMPONENTS Interpreter)
    add_custom_command(TARGET asobiyomi POST_BUILD COMMAND ${Python3_EXECUTABLE}
        ${CMAKE_CURRENT_SOURCE_DIR}/../switch/patch-unwinder.py $<TARGET_FILE:asobiyomi> ${CMAKE_NM} VERBATIM)
    nx_generate_nacp(asobiyomi.nacp NAME "Asobiyomi" AUTHOR "ophionos" VERSION ${APP_VERSION})
    set(ICON ${CMAKE_CURRENT_SOURCE_DIR}/icon/asobiyomi.jpg)
    add_custom_command(OUTPUT asobiyomi.nro
        COMMAND ${NX_ELF2NRO_EXE} $<TARGET_FILE:asobiyomi> asobiyomi.nro --icon=${ICON}
            --nacp=asobiyomi.nacp --romfsdir=${RESOURCES}
        DEPENDS asobiyomi asobiyomi.nacp ${ICON} ${CMAKE_CURRENT_BINARY_DIR}/resources.stamp VERBATIM)
    add_custom_target(nro ALL DEPENDS asobiyomi.nro)
else()
    find_package(Threads REQUIRED)
    target_link_libraries(asobiyomi PRIVATE Threads::Threads curl ${CMAKE_DL_LIBS} m)
endif()
