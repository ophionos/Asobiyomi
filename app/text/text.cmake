# Text whose letters join, move or run from the right: a library for the app and for the tests.
include(FetchContent)
FetchContent_Declare(harfbuzz
    URL https://github.com/harfbuzz/harfbuzz/releases/download/15.2.0/harfbuzz-15.2.0.tar.xz
    URL_HASH SHA256=e2ec49090744383cdbe7df808c1cedaafba06a97be8dc4211fe546ba585f12cb
    SOURCE_SUBDIR none)
FetchContent_Declare(sheenbidi
    GIT_REPOSITORY https://github.com/Tehreer/SheenBidi.git
    GIT_TAG ad1e91b4fc0f70480bd817931c05699837b1b7fb # 3.1.0
    SOURCE_SUBDIR none)
FetchContent_MakeAvailable(harfbuzz sheenbidi)
# Each has one file that includes all others. HB_LEAN leaves out what we don't use: drawing, files, variable fonts, Apple's rules.
add_library(text STATIC ${CMAKE_CURRENT_LIST_DIR}/Shaping.cpp ${CMAKE_CURRENT_LIST_DIR}/Languages.cpp ${harfbuzz_SOURCE_DIR}/src/harfbuzz.cc ${sheenbidi_SOURCE_DIR}/Source/SheenBidi.c)
target_include_directories(text PUBLIC ${CMAKE_CURRENT_LIST_DIR})
target_include_directories(text SYSTEM PRIVATE ${harfbuzz_SOURCE_DIR}/src ${sheenbidi_SOURCE_DIR}/Headers)
target_include_directories(text PRIVATE ${sheenbidi_SOURCE_DIR}/Source)
target_compile_definitions(text PRIVATE HB_LEAN HB_NO_AAT HB_NO_MT SB_CONFIG_UNITY)
