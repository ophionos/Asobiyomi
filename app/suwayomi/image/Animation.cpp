#include "image/Animation.hpp"

#include <exception>
#include <mutex>
#include <optional>
#include <utility>

#include "image/Decoders.hpp"

namespace snx::image {

namespace {

// Browsers do the same: files that say 0 or 10 ms were made for viewers that couldn't go so fast.
int shownFor(int milliseconds) {
    return milliseconds <= 10 ? 100 : milliseconds;
}

constexpr std::int64_t kLateMs = 100;  // later than this, the time that was lost isn't made up for

}  // namespace

std::unique_ptr<Frames> openFrames(std::string_view bytes, const DecodeLimits& limits) {
    const auto header = readHeader(bytes);
    // Its canvas, the one before, the picture that is handed over and the same in its final size.
    if (!header.ok() || !header.value().animated ||
        core::rgbaBytes(header.value().size) * 4 + header.value().extraDecodeBytes > limits.maxDecodeBytes) {
        return nullptr;
    }
    switch (header.value().format) {
        case ImageFormat::Gif: return detail::gifFrames(bytes);
        case ImageFormat::Webp: return detail::webpFrames(bytes);
        case ImageFormat::Avif: return detail::avifFrames(bytes);
        case ImageFormat::Jxl: return detail::jxlFrames(bytes, limits.maxDecodeBytes);
        default: return nullptr;
    }
}

struct Player::State {
    // Never changes.
    ImagePtr image;
    DecodeLimits limits;
    int maxTextureSide = 0;
    net::CancelToken cancel;

    // Only for the one decode that runs at a time.
    std::unique_ptr<Frames> frames;
    RgbaImage picture;
    int inThisRound = 0;
    int rounds = 0;

    std::mutex mutex;  // guards what follows
    struct Ready {
        ImagePtr image;  // nothing: the picture that shows already
        int milliseconds = 0;
    };
    std::optional<Ready> ready;
    bool ended = false;
};

Player::Player(ImagePtr image, Work work, const DecodeLimits& limits, int maxTextureSide)
    : state_(std::make_shared<State>()), work_(std::move(work)) {
    state_->image = std::move(image);
    state_->limits = limits;
    state_->maxTextureSide = maxTextureSide;
}

Player::~Player() {
    state_->cancel.cancel();
}

void Player::order() {
    work_([state = state_] {
        try {
            decode(*state);
        } catch (const std::exception&) {  // no memory
            std::lock_guard<std::mutex> lock(state->mutex);
            state->ended = true;
        }
    });
}

void Player::decode(State& s) {
    const auto end = [&s] {
        s.frames.reset();
        s.picture = {};
        std::lock_guard<std::mutex> lock(s.mutex);
        s.ended = true;
    };
    if (s.cancel.cancelled()) {
        return end();
    }
    if (!s.frames) {
        s.frames = openFrames(*s.image->animation(), s.limits);
        if (!s.frames) {
            return end();
        }
    }
    int milliseconds = 0;
    if (!s.frames->next(s.picture, milliseconds, s.cancel)) {
        ++s.rounds;
        // A single picture needs no repeating, and a damaged file may have none.
        if (s.inThisRound < 2 || (s.frames->plays > 0 && s.rounds >= s.frames->plays) || !s.frames->rewind() ||
            !s.frames->next(s.picture, milliseconds, s.cancel)) {
            return end();
        }
        s.inThisRound = 0;
    }
    State::Ready ready;
    ready.milliseconds = shownFor(milliseconds);
    if (s.rounds > 0 || s.inThisRound > 0) {
        const core::ImageSize size = s.image->size();
        RgbaImage picture;
        if (s.picture.size == size) {
            picture = s.picture;
        } else {
            auto shrunk = shrinkImage(s.picture, size, s.cancel);
            if (!shrunk.ok()) {
                return end();
            }
            picture = std::move(shrunk).value();
        }
        if (s.image->gray()) {
            toGray(picture);
        }
        ready.image = std::make_shared<const DecodedImage>(std::move(picture), s.maxTextureSide, s.image->format(),
                                                           s.image->sourceSize());
    }
    ++s.inThisRound;
    std::lock_guard<std::mutex> lock(s.mutex);
    s.ready = std::move(ready);
}

ImagePtr Player::advance(std::int64_t nowMs) {
    if (due_ < 0) {
        due_ = nowMs;
        order();
        return nullptr;
    }
    if (nowMs < due_) {
        return nullptr;
    }
    std::optional<State::Ready> ready;
    {
        std::lock_guard<std::mutex> lock(state_->mutex);
        ready.swap(state_->ready);
    }
    if (!ready) {
        return nullptr;
    }
    due_ = (nowMs - due_ > kLateMs ? nowMs : due_) + ready->milliseconds;
    order();
    if (ready->image && onMoving) {
        std::exchange(onMoving, nullptr)();
    }
    return ready->image;
}

}  // namespace snx::image
