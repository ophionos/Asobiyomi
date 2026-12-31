#pragma once

#include <cstdint>
#include <functional>
#include <memory>
#include <string_view>

#include "image/Decode.hpp"
#include "image/DecodedImage.hpp"

// Animated pages. Ours, not from suwayomi-nx. The first picture is decoded like any other page; this is for those behind it.
namespace snx::image {

// The pictures of an animation, one after the other. Keeps looking at the file it was opened with.
class Frames {
  public:
    virtual ~Frames() = default;
    // The next picture, as large as the whole animation, and how long it shows. False after the last one, and where the file is
    // damaged or the memory doesn't suffice.
    virtual bool next(RgbaImage& picture, int& milliseconds, const net::CancelToken& cancel) = 0;
    // From the first one again.
    virtual bool rewind() = 0;
    // How often it plays. 0: without end.
    int plays = 0;
};

// Nothing if it is no animation, or one that would need more memory than `limits` allow.
std::unique_ptr<Frames> openFrames(std::string_view bytes, const DecodeLimits& limits);

// Plays one animated image: decodes one picture ahead on another thread, and says when it is due. When decoding takes longer than
// a picture should show, it plays slower. Main thread only; it may go at any time.
class Player {
  public:
    using Work = std::function<void(std::function<void()>)>;  // runs something on another thread
    Player(ImagePtr image, Work work, const DecodeLimits& limits, int maxTextureSide);
    ~Player();
    Player(const Player&) = delete;
    Player& operator=(const Player&) = delete;

    // Once a frame while the image is on screen: the picture that replaces the one shown, as large as the image and cut into the
    // same tiles. Nothing while that one stays.
    ImagePtr advance(std::int64_t nowMs);
    std::function<void()> onMoving;  // the second picture came

  private:
    struct State;
    static void decode(State& state);
    void order();

    std::shared_ptr<State> state_;
    Work work_;
    std::int64_t due_ = -1;
};

}  // namespace snx::image
