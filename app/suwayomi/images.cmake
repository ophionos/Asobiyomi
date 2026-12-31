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

# JPEG XL: libjxl from its authors, and the two files of Highway that it needs. Only the decoder, without what turns a file back into
# a JPEG or unpacks notes about the picture: so neither Brotli nor a colour library is needed. Its own CMake files build much more.
FetchContent_Declare(libjxl
    URL https://github.com/libjxl/libjxl/archive/5a7da83447212fe4900fc29ce97430b881caa67e.tar.gz # 0.13.0
    URL_HASH SHA256=a914d80c4da5ad453e3c8232486298bec0442bf8a16ff855a2d3c7936125c0ea
    SOURCE_SUBDIR none)
FetchContent_Declare(highway
    URL https://github.com/google/highway/archive/457c891775a7397bdb0376bb1031e6e027af1c48.tar.gz # 1.2.0
    URL_HASH SHA256=5124b0501c98d9930dbb065bfa1a5bbbd59ce0f12facb7e1e33aaef01a5f1f1a
    SOURCE_SUBDIR none)
FetchContent_MakeAvailable(libjxl highway)
include(${libjxl_SOURCE_DIR}/lib/jxl_lists.cmake)
set(JXL_SOURCES ${JPEGXL_INTERNAL_DEC_SOURCES})
list(FILTER JXL_SOURCES INCLUDE REGEX "\\.cc$")
list(TRANSFORM JXL_SOURCES PREPEND ${libjxl_SOURCE_DIR}/lib/)
set(JPEGXL_MAJOR_VERSION 0)
set(JPEGXL_MINOR_VERSION 13)
set(JPEGXL_PATCH_VERSION 0)
set(JXL_HEADERS ${CMAKE_CURRENT_BINARY_DIR}/jxl-headers)
configure_file(${libjxl_SOURCE_DIR}/lib/jxl/version.h.in ${JXL_HEADERS}/jxl/version.h)
foreach(NAME JXL JXL_CMS)
    string(TOLOWER ${NAME} FILE)
    file(CONFIGURE OUTPUT ${JXL_HEADERS}/jxl/${FILE}_export.h CONTENT "#pragma once\n#define ${NAME}_EXPORT\n#define ${NAME}_DEPRECATED\n")
endforeach()
add_library(jxl_decoder STATIC EXCLUDE_FROM_ALL ${JXL_SOURCES}
    ${highway_SOURCE_DIR}/hwy/aligned_allocator.cc ${highway_SOURCE_DIR}/hwy/targets.cc
    ${highway_SOURCE_DIR}/hwy/per_target.cc ${highway_SOURCE_DIR}/hwy/abort.cc)
target_include_directories(jxl_decoder SYSTEM PUBLIC ${JXL_HEADERS} ${libjxl_SOURCE_DIR}/lib/include)
target_include_directories(jxl_decoder PRIVATE ${libjxl_SOURCE_DIR} ${highway_SOURCE_DIR})
target_compile_definitions(jxl_decoder PUBLIC JXL_STATIC_DEFINE HWY_STATIC_DEFINE
    PRIVATE JPEGXL_ENABLE_TRANSCODE_JPEG=0 JPEGXL_ENABLE_BOXES=0)
target_compile_options(jxl_decoder PRIVATE -w -fno-exceptions -fno-rtti -fmath-errno -fmerge-all-constants)

file(GLOB IMAGE_SOURCES ${CMAKE_CURRENT_LIST_DIR}/image/*.cpp)
add_library(images STATIC ${IMAGE_SOURCES} ${libwebp_SOURCE_DIR}/src/demux/anim_decode.c ${libwebp_SOURCE_DIR}/src/demux/demux.c
    ${CMAKE_CURRENT_LIST_DIR}/core/ImageGeometry.cpp
    ${CMAKE_CURRENT_LIST_DIR}/core/MemoryPressure.cpp)
target_include_directories(images PUBLIC ${CMAKE_CURRENT_LIST_DIR} PRIVATE ${libwebp_SOURCE_DIR}/src ${libwebp_SOURCE_DIR})
target_link_libraries(images PRIVATE webpdecoder avif jxl_decoder)
if(NINTENDO_SWITCH)
    target_link_libraries(images PRIVATE jpeg png16 z)
else()
    find_package(JPEG REQUIRED)
    find_package(PNG REQUIRED)
    find_package(Threads REQUIRED)
    target_link_libraries(images PRIVATE JPEG::JPEG PNG::PNG Threads::Threads)
endif()
