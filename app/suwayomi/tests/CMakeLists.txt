# The tests of the code from suwayomi-nx, and of our own C++ that needs no window. tools/test-cpp.sh runs them.
cmake_minimum_required(VERSION 3.24)
project(asobiyomi-tests LANGUAGES C CXX)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
include(FetchContent)
FetchContent_Declare(doctest
    URL https://github.com/doctest/doctest/archive/refs/tags/v2.4.12.tar.gz
    URL_HASH SHA256=73381c7aa4dee704bd935609668cf41880ea7f19fa0504a200e13b74999c2d70
    SOURCE_SUBDIR none)
FetchContent_MakeAvailable(doctest)
include(../images.cmake)
include(../../text/text.cmake)
get_filename_component(HERE ${CMAKE_CURRENT_SOURCE_DIR}/.. ABSOLUTE)
file(GLOB CASES test_*.cpp)
add_executable(tests main.cpp ${CASES} ${HERE}/core/ReaderMath.cpp ${HERE}/core/StripMath.cpp ${HERE}/ui/GridLayout.cpp
    ${HERE}/ui/reader/ReaderModel.cpp ${HERE}/ui/reader/StripModel.cpp)
target_include_directories(tests PRIVATE ${doctest_SOURCE_DIR})
target_compile_definitions(tests PRIVATE SNX_FIXTURES_DIR="${CMAKE_CURRENT_SOURCE_DIR}"
    SCRIPT_FONTS="${CMAKE_CURRENT_SOURCE_DIR}/../../resources/font/scripts/")
target_compile_options(tests PRIVATE -Wall -Wextra)
target_link_libraries(tests PRIVATE images text)
option(SANITIZE "Look for wrong memory use too" ON)
if(SANITIZE)
    target_compile_options(tests PRIVATE -fsanitize=address,undefined -fno-omit-frame-pointer)
    target_link_options(tests PRIVATE -fsanitize=address,undefined)
    target_compile_options(images PRIVATE -fsanitize=address,undefined -fno-omit-frame-pointer)
    target_compile_options(text PRIVATE -fsanitize=address,undefined -fno-omit-frame-pointer)
endif()
