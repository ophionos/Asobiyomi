// JPEG XL through libjxl. Ours, not from suwayomi-nx. Full size only.

#include <algorithm>
#include <cstddef>
#include <cstdlib>
#include <memory>
#include <optional>
#include <string>

#include <jxl/color_encoding.h>
#include <jxl/decode.h>

#include "image/Decoders.hpp"

namespace snx::image::detail {

namespace {

constexpr std::size_t kPieceBytes = 64 * 1024;  // between two looks at the cancel token
constexpr std::uint64_t kHeaderMemory = 16 * core::kMiB;

// What libjxl takes is counted and limited: its header doesn't tell how much that will be.
struct Memory {
    std::uint64_t left;
    bool refused = false;
};
// In front of each block, its size. As large as the strictest alignment.
constexpr std::size_t kBefore = alignof(std::max_align_t);

void* take(void* opaque, std::size_t size) {
    auto& memory = *static_cast<Memory*>(opaque);
    if (size > memory.left) {
        memory.refused = true;
        return nullptr;
    }
    auto* block = static_cast<unsigned char*>(std::malloc(size + kBefore));
    if (block == nullptr) {
        memory.refused = true;
        return nullptr;
    }
    memory.left -= size;
    *reinterpret_cast<std::size_t*>(block) = size;
    return block + kBefore;
}

void giveBack(void* opaque, void* address) {
    if (address != nullptr) {
        auto* block = static_cast<unsigned char*>(address) - kBefore;
        static_cast<Memory*>(opaque)->left += *reinterpret_cast<std::size_t*>(block);
        std::free(block);
    }
}

using Decoder = std::unique_ptr<JxlDecoder, decltype(&JxlDecoderDestroy)>;

Decoder create(Memory& memory, int events) {
    const JxlMemoryManager manager{&memory, take, giveBack};
    Decoder decoder(JxlDecoderCreate(&manager), JxlDecoderDestroy);
    if (decoder && (JxlDecoderSubscribeEvents(decoder.get(), events) != JXL_DEC_SUCCESS ||
                    JxlDecoderSetUnpremultiplyAlpha(decoder.get(), JXL_TRUE) != JXL_DEC_SUCCESS)) {
        decoder.reset();
    }
    return decoder;
}

ImageError failed(const Memory& memory, const char* what) {
    if (memory.refused) {
        return imageError(ImageErrorKind::TooLarge, "not enough memory to decode the JPEG XL");
    }
    return imageError(ImageErrorKind::Corrupt, std::string("broken JPEG XL: ") + what);
}

const std::uint8_t* data(std::string_view bytes) {
    return reinterpret_cast<const std::uint8_t*>(bytes.data());
}

bool basicInfo(std::string_view bytes, Memory& memory, JxlBasicInfo& info) {
    const Decoder decoder = create(memory, JXL_DEC_BASIC_INFO);
    if (!decoder || JxlDecoderSetInput(decoder.get(), data(bytes), bytes.size()) != JXL_DEC_SUCCESS) {
        return false;
    }
    JxlDecoderCloseInput(decoder.get());
    return JxlDecoderProcessInput(decoder.get()) == JXL_DEC_BASIC_INFO &&
           JxlDecoderGetBasicInfo(decoder.get(), &info) == JXL_DEC_SUCCESS;
}

// Reads one picture after the other.
class Reader {
  public:
    Reader(std::string_view bytes, std::uint64_t maxMemory)
        : bytes_(bytes),
          memory_{maxMemory},
          decoder_(create(memory_, JXL_DEC_BASIC_INFO | JXL_DEC_COLOR_ENCODING | JXL_DEC_FRAME | JXL_DEC_FULL_IMAGE)) {}

    // Nothing if `out` has the next one.
    std::optional<ImageError> picture(RgbaImage& out, const net::CancelToken& cancel) {
        if (!decoder_) {
            return failed(memory_, "no decoder");
        }
        constexpr JxlPixelFormat kRgba{4, JXL_TYPE_UINT8, JXL_NATIVE_ENDIAN, 0};
        for (;;) {
            switch (JxlDecoderProcessInput(decoder_.get())) {
                case JXL_DEC_NEED_MORE_INPUT: {
                    const std::size_t begin = end_ - JxlDecoderReleaseInput(decoder_.get());
                    if (cancel.cancelled()) {
                        return imageError(ImageErrorKind::Cancelled, "cancelled");
                    }
                    if (end_ == bytes_.size()) {
                        return failed(memory_, "it ends too early");
                    }
                    end_ = std::min(bytes_.size(), end_ + kPieceBytes);
                    if (JxlDecoderSetInput(decoder_.get(), data(bytes_) + begin, end_ - begin) != JXL_DEC_SUCCESS) {
                        return failed(memory_, "its data");
                    }
                    if (end_ == bytes_.size()) {
                        JxlDecoderCloseInput(decoder_.get());
                    }
                    break;
                }
                case JXL_DEC_BASIC_INFO:
                    if (JxlDecoderGetBasicInfo(decoder_.get(), &info_) != JXL_DEC_SUCCESS) {
                        return failed(memory_, "its header");
                    }
                    break;
                case JXL_DEC_COLOR_ENCODING: {
                    // Only for pictures that were stored in the format's own colours; the others stay as they are, like a JPEG's.
                    JxlColorEncoding srgb{};
                    srgb.color_space = JXL_COLOR_SPACE_RGB;
                    srgb.white_point = JXL_WHITE_POINT_D65;
                    srgb.primaries = JXL_PRIMARIES_SRGB;
                    srgb.transfer_function = JXL_TRANSFER_FUNCTION_SRGB;
                    srgb.rendering_intent = JXL_RENDERING_INTENT_RELATIVE;
                    (void)JxlDecoderSetPreferredColorProfile(decoder_.get(), &srgb);
                    break;
                }
                case JXL_DEC_FRAME: {
                    JxlFrameHeader frame;
                    if (JxlDecoderGetFrameHeader(decoder_.get(), &frame) != JXL_DEC_SUCCESS) {
                        return failed(memory_, "its header");
                    }
                    const JxlAnimationHeader& time = info_.animation;
                    const double seconds = info_.have_animation != JXL_FALSE && time.tps_numerator > 0
                                               ? static_cast<double>(frame.duration) * time.tps_denominator / time.tps_numerator
                                               : 0;
                    milliseconds_ = static_cast<int>(std::min(seconds, 60.0) * 1000 + 0.5);
                    break;
                }
                case JXL_DEC_NEED_IMAGE_OUT_BUFFER: {
                    out.size = {static_cast<int>(info_.xsize), static_cast<int>(info_.ysize)};
                    out.hasAlpha = info_.alpha_bits > 0;
                    std::size_t size = 0;
                    if (JxlDecoderImageOutBufferSize(decoder_.get(), &kRgba, &size) != JXL_DEC_SUCCESS ||
                        size != core::rgbaBytes(out.size)) {
                        return failed(memory_, "its size");
                    }
                    if (!counted_) {
                        if (size > memory_.left) {
                            memory_.refused = true;
                            return failed(memory_, "");
                        }
                        memory_.left -= size;
                        counted_ = true;
                    }
                    out.pixels.resize(size);
                    if (JxlDecoderSetImageOutBuffer(decoder_.get(), &kRgba, out.pixels.data(), size) != JXL_DEC_SUCCESS) {
                        return failed(memory_, "its pixels");
                    }
                    break;
                }
                case JXL_DEC_FULL_IMAGE: return std::nullopt;
                default: return failed(memory_, "its data");  // or there is no other picture
            }
        }
    }
    int milliseconds() const { return milliseconds_; }  // how long the picture shows

  private:
    std::string_view bytes_;
    Memory memory_;
    Decoder decoder_;
    JxlBasicInfo info_{};
    std::size_t end_ = 0;  // so much of the file libjxl was given
    bool counted_ = false;  // the pixels, in memory_
    int milliseconds_ = 0;
};

class JxlFrames : public Frames {
  public:
    JxlFrames(std::string_view bytes, std::uint64_t maxMemory) : bytes_(bytes), maxMemory_(maxMemory) {
        Memory memory{kHeaderMemory};
        JxlBasicInfo info;
        if (basicInfo(bytes, memory, info)) {
            plays = static_cast<int>(std::min<std::uint32_t>(info.animation.num_loops, 1u << 30));
        }
        (void)rewind();
    }
    bool next(RgbaImage& picture, int& milliseconds, const net::CancelToken& cancel) override {
        if (reader_->picture(picture, cancel)) {
            return false;
        }
        milliseconds = reader_->milliseconds();
        return true;
    }
    bool rewind() override {
        reader_ = std::make_unique<Reader>(bytes_, maxMemory_);
        return true;
    }

  private:
    std::string_view bytes_;
    std::uint64_t maxMemory_;
    std::unique_ptr<Reader> reader_;
};

}  // namespace

ImageResultOf<ImageHeader> jxlHeader(std::string_view bytes) {
    Memory memory{kHeaderMemory};
    JxlBasicInfo info;
    if (!basicInfo(bytes, memory, info)) {
        return failed(memory, "its header");
    }
    constexpr std::uint32_t kMost = 1u << 30;  // the format's own limit: more than this isn't a picture
    if (info.xsize > kMost || info.ysize > kMost) {
        return failed(memory, "its size");
    }
    ImageHeader header;
    header.format = ImageFormat::Jxl;
    header.size = {static_cast<int>(info.xsize), static_cast<int>(info.ysize)};
    header.hasAlpha = info.alpha_bits > 0;
    header.animated = info.have_animation != JXL_FALSE;
    header.lossless = info.uses_original_profile != JXL_FALSE;
    return header;
}

ImageResultOf<RgbaImage> decodeJxl(std::string_view bytes, std::uint64_t maxMemory, const net::CancelToken& cancel) {
    Reader reader(bytes, maxMemory);
    RgbaImage out;
    if (auto error = reader.picture(out, cancel)) {
        return *error;
    }
    return out;
}

std::unique_ptr<Frames> jxlFrames(std::string_view bytes, std::uint64_t maxMemory) {
    return std::make_unique<JxlFrames>(bytes, maxMemory);
}

}  // namespace snx::image::detail
