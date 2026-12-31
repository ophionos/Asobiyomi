#pragma once

#include <cstdint>

// The limits of images and reader. Ours, not suwayomi-nx's: only what the adapted files need, with its measured numbers.
// The core's limits are in crates/asobi-core/src/limits.rs.
namespace snx::core {

inline constexpr std::uint64_t kMiB = 1024 * 1024;

struct RuntimeProfile {
    std::uint64_t imageCacheBytes = 256 * kMiB;     // decoded pages
    std::uint64_t coverCacheBytes = 48 * kMiB;      // decoded covers
    std::uint64_t textureBudgetBytes = 256 * kMiB;  // pictures handed to the graphics chip
    std::uint64_t maxDecodeBytes = 512 * kMiB;      // one image while it is decoded, with all the decoder needs
    std::uint64_t maxOutputBytes = 128 * kMiB;      // what is left of it afterwards: a larger one is shrunk
    float maxDecodeScale = 4.0f;                    // decode up to this many times the screen, for zooming
    float maxZoom = 4.0f;
    int maxImageSide = 65535;     // the most a JPEG can have
    int maxTextureSide = 2048;    // larger pictures are cut into tiles
    int shrinkSlackPercent = 15;  // a picture this little too large is left to the graphics chip
    int decodeThreads = 2;
    std::uint64_t decodeThreadStackBytes = 1 * kMiB;

    int prefetchBehind = 1;  // pages
    int prefetchAhead = 3;
    int pagesAheadOnCard = 15;  // these are only stored, not decoded
    int nextChapterPrefetchPages = 2;
    bool backgroundPrefetch = true;
    int webtoonTilesAround = 4;  // rows of tiles above and below the screen
    int stripScreensBehind = 1;
    int stripScreensAhead = 3;
    int stripZoomPages = 2;

    int progressSyncMs = 5000;  // progress is written at most this often, and when leaving a chapter

    // Memory use, in percent, for MemoryPressure.
    int pressurePercent = 85;
    int pressureShrinkPercent = 50;
    int pressureRecoverPercent = 75;
};

// Smaller where there is little memory: started from the Album, an app gets about 260 MB.
inline RuntimeProfile profileFor(std::uint64_t totalMemory) {
    RuntimeProfile p;
    if (totalMemory == 0 || totalMemory > 1024 * kMiB)
        return p;
    p.imageCacheBytes = 40 * kMiB;
    p.coverCacheBytes = 10 * kMiB;
    p.textureBudgetBytes = 40 * kMiB;
    p.maxDecodeBytes = p.maxOutputBytes = 26 * kMiB;
    p.maxDecodeScale = p.maxZoom = 2.0f;
    p.decodeThreads = 1;
    p.prefetchAhead = 1;
    p.pagesAheadOnCard = 5;
    p.nextChapterPrefetchPages = 0;
    p.backgroundPrefetch = false;
    p.webtoonTilesAround = p.stripScreensAhead = p.stripZoomPages = 1;
    p.stripScreensBehind = 0;
    return p;
}

}  // namespace snx::core
