#pragma once

#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "core/ImageGeometry.hpp"
#include "core/StripMath.hpp"
#include "image/Decode.hpp"

namespace snx::image {

// A finished image, ready for the screen (WP-07): RGBA pixels at the size it will be drawn, cut into tiles that each fit one
// GPU texture (no side over RuntimeProfile::maxTextureSide, SAFETY.md S7). Never changes once made, so any thread may read it;
// the caches and the UI share it through ImagePtr. The UI makes one texture per tile, on the main thread only.
class DecodedImage {
  public:
    // `content`: also looks for what is inside of empty borders.
    // `animation`: the file, if there are more pictures in it.
    DecodedImage(RgbaImage image, int maxTextureSide, ImageFormat format, core::ImageSize sourceSize, bool content = false,
                 std::shared_ptr<const std::string> animation = nullptr);

    core::ImageSize size() const { return image_.size; }
    core::ImageSize sourceSize() const { return sourceSize_; }  // the image as it was stored
    ImageFormat format() const { return format_; }
    bool gray() const { return image_.gray; }
    bool hasAlpha() const { return image_.hasAlpha; }
    // The part inside of empty borders, in pixels of size(). All of it when there are none, or nobody looked.
    core::TileRect content() const { return content_; }
    // The same for a strip, where only the sides count. Nothing: the picture is empty, or nobody looked.
    const std::optional<core::StripSides>& sides() const { return sides_; }

    // The file this is the first picture of, for a Player. Nothing if it is the only one.
    const std::shared_ptr<const std::string>& animation() const { return animation_; }

    // What it counts for in a memory cache: its pixels, an animation's file, and a little bookkeeping.
    std::uint64_t bytes() const;

    // The whole image: width * 4 bytes per row, top to bottom.
    const std::uint8_t* pixels() const { return image_.pixels.data(); }

    // Row by row from the top (core::planTiles). A small image is one tile.
    const std::vector<core::TileRect>& tiles() const { return tiles_; }

    // Tile `index`'s pixels packed tightly (tile width * 4 bytes per row), the way a texture upload wants them. When the tile
    // is as wide as the image (any tile of a tall strip) that's a pointer into the image, no copy; otherwise the tile is
    // copied into `scratch`. nullptr for an index out of range.
    const std::uint8_t* tilePixels(std::size_t index, std::vector<std::uint8_t>& scratch) const;

  private:
    RgbaImage image_;
    core::TileRect content_;
    std::optional<core::StripSides> sides_;
    std::vector<core::TileRect> tiles_;
    ImageFormat format_;
    core::ImageSize sourceSize_;
    std::shared_ptr<const std::string> animation_;
};

// Ours: takes the color out of a picture, as bright as it looked.
void toGray(RgbaImage& image);

// Ours: the part of a picture that is left when borders of plain white or black are cut off, with a little of them kept. The
// whole picture when it is empty, or the borders are too narrow to matter.
core::TileRect findContent(const RgbaImage& image);
// Ours: how much of a picture is empty at the left and at the right, as shares of its width, with a little of it kept. Nothing when
// all of it is empty.
std::optional<core::StripSides> findSides(const RgbaImage& image);

using ImagePtr = std::shared_ptr<const DecodedImage>;

}  // namespace snx::image
