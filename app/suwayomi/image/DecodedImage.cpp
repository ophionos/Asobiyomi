#include "image/DecodedImage.hpp"

#include <algorithm>
#include <cstring>
#include <utility>

namespace snx::image {

DecodedImage::DecodedImage(RgbaImage image, int maxTextureSide, ImageFormat format, core::ImageSize sourceSize, bool content,
                           std::shared_ptr<const std::string> animation)
    : image_(std::move(image)), tiles_(core::planTiles(image_.size, maxTextureSide)), format_(format),
      sourceSize_(sourceSize), animation_(std::move(animation)) {
    content_ = content ? findContent(image_) : core::TileRect{0, 0, image_.size.width, image_.size.height};
    if (content) {
        sides_ = findSides(image_);
    }
}

namespace {

// 0: neither, 1: white, 2: black. Scans are never quite even.
int plain(const std::uint8_t* p) {
    constexpr int kNear = 40;
    if (p[0] > 255 - kNear && p[1] > 255 - kNear && p[2] > 255 - kNear) {
        return 1;
    }
    return p[0] < kNear && p[1] < kNear && p[2] < kNear ? 2 : 0;
}

}  // namespace

void toGray(RgbaImage& image) {
    std::uint8_t* p = image.pixels.data();
    const std::size_t count = image.pixels.size() / 4;
    for (std::size_t i = 0; i < count; ++i) {
        const unsigned light = (77U * p[i * 4] + 150U * p[i * 4 + 1] + 29U * p[i * 4 + 2]) >> 8;
        p[i * 4] = p[i * 4 + 1] = p[i * 4 + 2] = static_cast<std::uint8_t>(light);
    }
    image.gray = true;
}

core::TileRect findContent(const RgbaImage& image) {
    const int width = image.size.width, height = image.size.height;
    const core::TileRect whole{0, 0, width, height};
    if (width < 32 || height < 32 || image.hasAlpha) {
        return whole;
    }
    const std::uint8_t* pixels = image.pixels.data();
    // Whether `count` pixels from (x, y) are all `kind`, but for specks of dust.
    const auto even = [&](int x, int y, int dx, int dy, int count, int kind) {
        int others = 0;
        for (int i = 0; i < count; ++i, x += dx, y += dy) {
            if (plain(pixels + (static_cast<std::size_t>(y) * width + x) * 4) != kind && ++others > count / 300) {
                return false;
            }
        }
        return true;
    };
    // How many lines at one side are empty, at most `most`.
    const auto empty = [&](auto line, int most) {
        for (const int kind : {1, 2}) {
            int n = 0;
            while (n < most && line(n, kind)) {
                ++n;
            }
            if (n > 0) {
                return n;
            }
        }
        return 0;
    };
    int top = empty([&](int n, int kind) { return even(0, n, 1, 0, width, kind); }, height);
    if (top == height) {
        return whole;  // an empty page
    }
    int bottom = empty([&](int n, int kind) { return even(0, height - 1 - n, 1, 0, width, kind); }, height);
    const int rows = height - top - bottom;
    if (rows < height / 4) {
        return whole;  // a line of text on an empty page would fill the screen
    }
    int left = empty([&](int n, int kind) { return even(n, top, 0, 1, rows, kind); }, width);
    int right = empty([&](int n, int kind) { return even(width - 1 - n, top, 0, 1, rows, kind); }, width);
    if (width - left - right < width / 4) {
        return whole;
    }
    const int keep = std::max(width, height) / 200;
    for (int* side : {&top, &bottom, &left, &right}) {
        *side = std::max(0, *side - keep);
    }
    if (left + right < width / 50 && top + bottom < height / 50) {
        return whole;
    }
    return {left, top, width - left - right, height - top - bottom};
}

std::optional<core::StripSides> findSides(const RgbaImage& image) {
    const int width = image.size.width, height = image.size.height;
    if (width < 32 || height < 1 || image.hasAlpha) {
        return core::StripSides{};
    }
    // A strip is tall, and what is small in it isn't dust.
    const int specks = std::min(height / 300, 6);
    const std::uint8_t* pixels = image.pixels.data();
    int left = 0, right = 0;
    for (const int kind : {1, 2}) {
        // Row by row, as the pixels lie in memory: a column ends the border when it has more than specks.
        std::vector<int> others(static_cast<std::size_t>(width), 0);
        int from = width, to = 0;  // the columns before and from here on are empty so far
        for (int y = 0; y < height && (from > 0 || to < width); ++y) {
            const std::uint8_t* row = pixels + static_cast<std::size_t>(y) * width * 4;
            const auto full = [&](int x) { return plain(row + x * 4) != kind && ++others[static_cast<std::size_t>(x)] > specks; };
            for (int x = 0; x < from; ++x) {
                if (full(x)) {
                    from = x;
                    to = std::max(to, x + 1);
                }
            }
            for (int x = width - 1; x >= std::max(to, from); --x) {
                if (full(x)) {
                    to = x + 1;
                }
            }
        }
        if (from == width) {
            return std::nullopt;
        }
        left = std::max(left, from);
        right = std::max(right, width - to);
    }
    const int keep = std::max(2, width / 100);
    const auto share = [&](int side) { return static_cast<double>(std::max(0, side - keep)) / width; };
    return core::StripSides{share(left), share(right)};
}

std::uint64_t DecodedImage::bytes() const {
    return image_.pixels.size() + tiles_.size() * sizeof(core::TileRect) + sizeof(DecodedImage) +
           (animation_ ? animation_->size() : 0);
}

const std::uint8_t* DecodedImage::tilePixels(std::size_t index, std::vector<std::uint8_t>& scratch) const {
    if (index >= tiles_.size()) {
        return nullptr;
    }
    const core::TileRect& tile = tiles_[index];
    const std::size_t imageStride = static_cast<std::size_t>(image_.size.width) * 4;
    const std::uint8_t* start = image_.pixels.data() + static_cast<std::size_t>(tile.y) * imageStride +
                                static_cast<std::size_t>(tile.x) * 4;
    if (tile.width == image_.size.width) {
        return start;  // whole rows: already packed tightly
    }
    const std::size_t tileStride = static_cast<std::size_t>(tile.width) * 4;
    scratch.resize(tileStride * static_cast<std::size_t>(tile.height));
    for (int row = 0; row < tile.height; ++row) {
        std::memcpy(scratch.data() + static_cast<std::size_t>(row) * tileStride,
                    start + static_cast<std::size_t>(row) * imageStride, tileStride);
    }
    return scratch.data();
}

}  // namespace snx::image
