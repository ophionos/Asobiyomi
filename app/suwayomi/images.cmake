# Decoding images: a library for the app and for the tests. libwebp comes from its authors: devkitPro's is from before the fix of
# CVE-2023-4863. Only its decoder is built.
include(FetchContent)
FetchContent_Declare(libwebp
    GIT_REPOSITORY https://github.com/webmproject/libwebp.git
    GIT_TAG 4fa21912338357f89e4fd51cf2368325b59e9bd9 # 1.6.0
    SOURCE_SUBDIR none)
FetchContent_MakeAvailable(libwebp)
foreach(TOOL ANIM_UTILS CWEBP DWEBP GIF2WEBP IMG2WEBP VWEBP WEBPINFO LIBWEBPMUX WEBPMUX EXTRAS)
    set(WEBP_BUILD_${TOOL} OFF)
endforeach()
set(WEBP_USE_THREAD OFF)
add_subdirectory(${libwebp_SOURCE_DIR} ${libwebp_BINARY_DIR} EXCLUDE_FROM_ALL)

# AVIF: libavif from its authors, on dav1d from the system. Only the decoder.
FetchContent_Declare(libavif
    GIT_REPOSITORY https://github.com/AOMediaCodec/libavif.git
    GIT_TAG c5240fc79fe5c2407e10afd35f5505ef6333ea49 # 1.4.2
    SOURCE_SUBDIR none)
FetchContent_MakeAvailable(libavif)
set(BUILD_SHARED_LIBS OFF)
set(AVIF_CODEC_DAV1D SYSTEM)
set(AVIF_LIBYUV OFF)
set(AVIF_LIBSHARPYUV OFF)
if(NINTENDO_SWITCH)
    set(DAV1D_LIBRARY $ENV{DEVKITPRO}/portlibs/switch/lib/libdav1d.a CACHE FILEPATH "")
    set(DAV1D_INCLUDE_DIR $ENV{DEVKITPRO}/portlibs/switch/include CACHE PATH "")
endif()
add_subdirectory(${libavif_SOURCE_DIR} ${libavif_BINARY_DIR} EXCLUDE_FROM_ALL)

file(GLOB IMAGE_SOURCES ${CMAKE_CURRENT_LIST_DIR}/image/*.cpp)
add_library(images STATIC ${IMAGE_SOURCES} ${libwebp_SOURCE_DIR}/src/demux/anim_decode.c ${libwebp_SOURCE_DIR}/src/demux/demux.c
    ${CMAKE_CURRENT_LIST_DIR}/core/ImageGeometry.cpp
    ${CMAKE_CURRENT_LIST_DIR}/core/MemoryPressure.cpp)
target_include_directories(images PUBLIC ${CMAKE_CURRENT_LIST_DIR} PRIVATE ${libwebp_SOURCE_DIR}/src ${libwebp_SOURCE_DIR})
target_link_libraries(images PRIVATE webpdecoder avif)
if(NINTENDO_SWITCH)
    target_link_libraries(images PRIVATE jpeg png16 z)
else()
    find_package(JPEG REQUIRED)
    find_package(PNG REQUIRED)
    find_package(Threads REQUIRED)
    target_link_libraries(images PRIVATE JPEG::JPEG PNG::PNG Threads::Threads)
endif()
