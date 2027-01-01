#pragma once

#include <cstdint>
#include <deque>
#include <functional>
#include <map>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

#include "core/RuntimeProfile.hpp"
#include "image/Animation.hpp"
#include "image/Caches.hpp"
#include "image/Decode.hpp"
#include "image/DecodedImage.hpp"
#include "image/ImageError.hpp"
#include "image/WorkerPool.hpp"
#include "net/CancelToken.hpp"
#include "net/Priority.hpp"

// Loads images for the screens: from memory, or fetched as a file (which our core does: from the card or the network) and
// decoded on another thread. The interface is suwayomi-nx's, so that its reader works with it; the inside is ours and shorter,
// because our core does what its loader did with the network and the card.
//
// Main thread only. Decoding threads never call back: poll() hands over what they finished.
namespace snx::image {

enum class ImageKind {
    Page,   // the big cache
    Cover,  // their own smaller cache, so that a library never pushes out pages
};

struct LoadRequest {
    std::string url;     // names the image for the Fetcher
    core::ImageSize box; // fit inside this; a side of 0 = no limit that way (a long strip: {width, 0})
    net::Priority priority = net::Priority::Interactive;
    ImageKind kind = ImageKind::Page;
    bool fresh = false;  // not from the card: the file there may be damaged
};

using ImageResult = ImageResultOf<ImagePtr>;
using LoadCallback = std::function<void(const ImageResult&)>;

// Gets files. An error is a code for the interface (docs/DECISIONS.md, D16).
class Fetcher {
  public:
    struct Answer {
        std::string bytes;
        std::string error;   // empty when there are bytes
        std::string detail;
    };
    virtual ~Fetcher() = default;
    // `done` is called once, later, on the main thread, unless the fetch was cancelled.
    virtual std::uint64_t fetch(const std::string& url, bool fresh, std::function<void(Answer)> done) = 0;
    virtual void cancel(std::uint64_t id) = 0;
};

class ImageLoader {
  public:
    ImageLoader(Fetcher& fetcher, const core::RuntimeProfile& profile, core::ImageSize screen = {1280, 720});
    ~ImageLoader();
    ImageLoader(const ImageLoader&) = delete;
    ImageLoader& operator=(const ImageLoader&) = delete;

    // `done` runs once, from poll(), with the image or an error. A load that is cancelled before that never answers: its screen
    // may be gone. Loads of the same image share one fetch.
    void load(LoadRequest request, net::CancelToken cancel, LoadCallback done);

    // The decoded image if it is in memory right now, else nullptr.
    ImagePtr cached(const std::string& url, core::ImageSize box, ImageKind kind);

    // Ours: pages that are asked for from now on come without color. That is done where they are decoded, beside the interface. Those
    // that are there already have to be asked for again.
    void setGray(bool on) { gray_ = on; }

    // For an animated page while it is on screen, else nothing. It must be gone before the loader is.
    std::unique_ptr<Player> play(const ImagePtr& image);

    // Once a frame.
    void poll();

    void clearMemory();
    bool idle() const { return jobs_.empty() && decoding_.empty() && ready_.empty(); }
    std::uint64_t bytes() const { return pages_.bytes() + covers_.bytes(); }
    // For the log: fetched, decoded and answered from memory since the start.
    struct Counts {
        int fetched = 0, decoded = 0, hits = 0;
        std::int64_t decodeMs = 0;
    };
    Counts counts() const { return counts_; }
    // Hears why a picture could not be decoded, with its size, for the log.
    std::function<void(const std::string&)> onProblem;

  private:
    struct Waiter {
        core::ImageSize box;
        ImageKind kind;
        bool gray;
        net::CancelToken cancel;
        LoadCallback done;
    };
    struct Job {
        std::string url;
        net::Priority priority;
        bool fresh = false;
        std::uint64_t order = 0;
        std::uint64_t fetch = 0;  // the Fetcher's number while it is on its way
        bool fetching = false;
        net::CancelToken cancel;  // for the decoder
        std::vector<Waiter> waiters;
        // While it is decoded: how many waiters, and those that came later for the same size as one of them.
        std::size_t sizes = 0;
        std::vector<std::pair<std::size_t, Waiter>> late;
    };
    using JobPtr = std::shared_ptr<Job>;
    struct Decoded {
        JobPtr job;
        std::vector<ImageResult> results;  // one for each waiter there was
        std::int64_t ms = 0;
        std::string problem;  // for the log
    };

    core::ImageSize clampBox(core::ImageSize box) const;
    static std::string keyFor(const std::string& url, core::ImageSize box, bool gray) { return cacheKey(url, box) + (gray ? "g" : ""); }
    bool grayFor(ImageKind kind) const { return gray_ && kind == ImageKind::Page; }
    MemoryCache& cacheFor(ImageKind kind) { return kind == ImageKind::Cover ? covers_ : pages_; }
    void startFetches();
    void fetched(const JobPtr& job, Fetcher::Answer answer);
    void decode(const JobPtr& job, std::shared_ptr<const std::string> bytes);
    void answer(const Waiter& waiter, ImageResult result);

    Fetcher& fetcher_;
    core::RuntimeProfile profile_;
    core::ImageSize screen_;
    bool gray_ = false;
    MemoryCache pages_;
    MemoryCache covers_;
    std::map<std::string, JobPtr> jobs_;  // to be fetched, by url
    std::vector<JobPtr> decoding_;
    std::deque<std::function<void()>> ready_;
    std::uint64_t order_ = 0;
    Counts counts_;

    std::mutex mutex_;  // guards decoded_, the only thing the decoding threads touch
    std::vector<Decoded> decoded_;
    WorkerPool pool_;  // last: it stops before the rest goes
};

}  // namespace snx::image
