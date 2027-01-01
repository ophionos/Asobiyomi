#include "image/ImageLoader.hpp"

#include <algorithm>
#include <cstdlib>
#include <cmath>

namespace snx::image {

namespace {

// An extension hands over one page at a time, in the order it was asked. So few are asked for at once, and the page on screen
// doesn't wait behind pages for later. Covers don't have that problem.
constexpr int kPagesAtOnce = 2;
constexpr int kCoversAtOnce = 8;

}  // namespace

ImageLoader::ImageLoader(Fetcher& fetcher, const core::RuntimeProfile& profile, core::ImageSize screen)
    : fetcher_(fetcher),
      profile_(profile),
      screen_(screen),
      pages_(profile.imageCacheBytes),
      covers_(profile.coverCacheBytes),
      pool_(std::max(1, profile.decodeThreads), profile.decodeThreadStackBytes) {}

ImageLoader::~ImageLoader() {
    for (auto& [url, job] : jobs_) {
        if (job->fetching) {
            fetcher_.cancel(job->fetch);
        }
    }
    for (const JobPtr& job : decoding_) {
        job->cancel.cancel();
    }
    pool_.stop();
}

core::ImageSize ImageLoader::clampBox(core::ImageSize box) const {
    // Whichever way the console is held.
    const int longer = std::max(screen_.width, screen_.height);
    const int maxSide = std::max(static_cast<int>(std::lround(static_cast<float>(longer) * profile_.maxDecodeScale)), 1);
    return {box.width > 0 ? std::min(box.width, maxSide) : 0, box.height > 0 ? std::min(box.height, maxSide) : 0};
}

ImagePtr ImageLoader::cached(const std::string& url, core::ImageSize box, ImageKind kind) {
    return cacheFor(kind).get(keyFor(url, clampBox(box), grayFor(kind)));
}

void ImageLoader::load(LoadRequest request, net::CancelToken cancel, LoadCallback done) {
    Waiter waiter{clampBox(request.box), request.kind, grayFor(request.kind), cancel, std::move(done)};
    if (!request.fresh) {
        if (ImagePtr hit = cacheFor(request.kind).get(keyFor(request.url, waiter.box, waiter.gray))) {
            ++counts_.hits;
            answer(waiter, std::move(hit));
            return;
        }
    }
    if (!request.fresh) {
        // The same picture is being decoded at the same size.
        for (const JobPtr& job : decoding_) {
            for (std::size_t i = 0; job->url == request.url && i < job->sizes; ++i) {
                if (job->waiters[i].box == waiter.box && job->waiters[i].gray == waiter.gray && !job->cancel.cancelled()) {
                    job->late.emplace_back(i, std::move(waiter));
                    return;
                }
            }
        }
    }
    JobPtr& job = jobs_[request.url];
    if (!job) {
        job = std::make_shared<Job>();
        job->url = request.url;
        job->priority = request.priority;
        job->order = ++order_;
    }
    if (request.fresh && !job->fresh) {
        if (job->fetching) {
            fetcher_.cancel(job->fetch);
            job->fetching = false;
        }
        job->fresh = true;
    }
    job->priority = std::min(job->priority, request.priority);
    job->waiters.push_back(std::move(waiter));
}

void ImageLoader::answer(const Waiter& waiter, ImageResult result) {
    ready_.push_back([cancel = waiter.cancel, done = waiter.done, result = std::move(result)] {
        if (!cancel.cancelled()) {
            done(result);
        }
    });
}

void ImageLoader::poll() {
    std::vector<Decoded> decoded;
    {
        std::lock_guard<std::mutex> lock(mutex_);
        decoded.swap(decoded_);
    }
    for (Decoded& d : decoded) {
        ++counts_.decoded;
        counts_.decodeMs += d.ms;
        if (!d.problem.empty() && onProblem) {
            onProblem(d.job->url + ": " + d.problem);
        }
        const auto give = [&](const Waiter& waiter, const ImageResult& result) {
            if (result.ok()) {
                cacheFor(waiter.kind).put(keyFor(d.job->url, waiter.box, waiter.gray), result.value());
            }
            answer(waiter, result);
        };
        for (std::size_t i = 0; i < d.results.size(); ++i) {
            give(d.job->waiters[i], d.results[i]);
        }
        for (const auto& [i, waiter] : d.job->late) {
            give(waiter, d.results[i]);
        }
        decoding_.erase(std::find(decoding_.begin(), decoding_.end(), d.job));
    }

    // Loads that nobody waits for any more.
    const auto wanted = [](const Waiter& w) { return !w.cancel.cancelled(); };
    for (auto it = jobs_.begin(); it != jobs_.end();) {
        Job& job = *it->second;
        if (std::any_of(job.waiters.begin(), job.waiters.end(), wanted)) {
            ++it;
            continue;
        }
        if (job.fetching) {
            fetcher_.cancel(job.fetch);
        }
        it = jobs_.erase(it);
    }
    for (const JobPtr& job : decoding_) {
        if (std::none_of(job->waiters.begin(), job->waiters.end(), wanted) &&
            std::none_of(job->late.begin(), job->late.end(), [&](const auto& late) { return wanted(late.second); })) {
            job->cancel.cancel();
        }
    }
    startFetches();

    // A callback may ask for more, which waits until the next frame.
    std::deque<std::function<void()>> ready;
    ready.swap(ready_);
    for (auto& call : ready) {
        call();
    }
}

void ImageLoader::startFetches() {
    for (const ImageKind kind : {ImageKind::Page, ImageKind::Cover}) {
        const auto isKind = [kind](const JobPtr& job) { return job->waiters.front().kind == kind; };
        int running = 0;
        std::vector<JobPtr> waiting;
        for (const auto& [url, job] : jobs_) {
            if (!isKind(job)) {
                continue;
            }
            if (job->fetching) {
                ++running;
            } else {
                waiting.push_back(job);
            }
        }
        std::sort(waiting.begin(), waiting.end(), [](const JobPtr& a, const JobPtr& b) {
            return a->priority != b->priority ? a->priority < b->priority : a->order < b->order;
        });
        const int limit = kind == ImageKind::Page ? kPagesAtOnce : kCoversAtOnce;
        for (const JobPtr& job : waiting) {
            if (running++ >= limit) {
                break;
            }
            job->fetching = true;
            ++counts_.fetched;
            job->fetch = fetcher_.fetch(job->url, job->fresh, [this, job](Fetcher::Answer answer) { fetched(job, std::move(answer)); });
        }
    }
}

void ImageLoader::fetched(const JobPtr& job, Fetcher::Answer got) {
    jobs_.erase(job->url);
    if (!got.error.empty()) {
        ImageError error = imageError(ImageErrorKind::Network, got.error, std::atoi(got.detail.c_str()));
        error.detail     = got.detail;
        for (const Waiter& waiter : job->waiters) {
            answer(waiter, error);
        }
        return;
    }
    job->sizes = job->waiters.size();
    decoding_.push_back(job);
    decode(job, std::make_shared<const std::string>(std::move(got.bytes)));
}

void ImageLoader::decode(const JobPtr& job, std::shared_ptr<const std::string> bytes) {
    // The waiters don't change from here on.
    pool_.post(static_cast<int>(job->priority), [this, job, bytes] {
        const std::int64_t start = steadyMs();
        Decoded out;
        out.job = job;
        std::map<std::string, ImageResult> done;  // two waiters may want the same box
        for (const Waiter& waiter : job->waiters) {
            const bool fills      = waiter.kind == ImageKind::Cover;
            const std::string key = keyFor(fills ? "cover" : "", waiter.box, waiter.gray);
            auto found = done.find(key);
            if (found == done.end()) {
                DecodeInfo info;
                DecodeLimits limits = decodeLimitsFrom(profile_);
                limits.fills        = fills;
                auto pixels = decodeImage(*bytes, waiter.box, limits, job->cancel, &info);
                if (!pixels.ok() && pixels.error().kind != ImageErrorKind::Cancelled) {
                    out.problem = pixels.error().message;
                }
                if (pixels.ok() && waiter.gray) {
                    toGray(pixels.value());
                }
                const bool moves = info.header.animated && waiter.kind == ImageKind::Page;
                ImageResult result = pixels.ok()
                    ? ImageResult(std::make_shared<const DecodedImage>(std::move(pixels).value(), profile_.maxTextureSide,
                                                                       info.header.format, info.header.size,
                                                                       waiter.kind == ImageKind::Page,
                                                                       moves ? bytes : nullptr))
                    : ImageResult(imageError(pixels.error().kind, imageErrorKindName(pixels.error().kind)));
                found = done.emplace(key, std::move(result)).first;
            }
            out.results.push_back(found->second);
        }
        out.ms = steadyMs() - start;
        std::lock_guard<std::mutex> lock(mutex_);
        decoded_.push_back(std::move(out));
    });
}

std::unique_ptr<Player> ImageLoader::play(const ImagePtr& image) {
    if (!image || !image->animation()) {
        return nullptr;
    }
    return std::make_unique<Player>(
        image, [this](std::function<void()> work) { pool_.post(static_cast<int>(net::Priority::Interactive), std::move(work)); },
        decodeLimitsFrom(profile_), profile_.maxTextureSide);
}

void ImageLoader::clearMemory() {
    pages_.clear();
    covers_.clear();
}

}  // namespace snx::image
