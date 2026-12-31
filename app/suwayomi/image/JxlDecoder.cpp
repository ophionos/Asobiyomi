// JPEG XL through libjxl. Ours, not from suwayomi-nx. Full size only. Of an animation the first picture shows.

#include <algorithm>
#include <cstddef>
#include <cstdlib>
#include <memory>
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

}  // namespace

ImageResultOf<ImageHeader> jxlHeader(std::string_view bytes) {
    Memory memory{kHeaderMemory};
    const Decoder decoder = create(memory, JXL_DEC_BASIC_INFO);
    JxlBasicInfo info;
    if (!decoder || JxlDecoderSetInput(decoder.get(), data(bytes), bytes.size()) != JXL_DEC_SUCCESS) {
        return failed(memory, "no decoder");
    }
    JxlDecoderCloseInput(decoder.get());
    if (JxlDecoderProcessInput(decoder.get()) != JXL_DEC_BASIC_INFO ||
        JxlDecoderGetBasicInfo(decoder.get(), &info) != JXL_DEC_SUCCESS) {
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
    header.lossless = info.uses_original_profile != JXL_FALSE;
    return header;
}

ImageResultOf<RgbaImage> decodeJxl(std::string_view bytes, std::uint64_t maxMemory, const net::CancelToken& cancel) {
    Memory memory{maxMemory};
    const Decoder decoder = create(memory, JXL_DEC_BASIC_INFO | JXL_DEC_COLOR_ENCODING | JXL_DEC_FULL_IMAGE);
    if (!decoder) {
        return failed(memory, "no decoder");
    }
    constexpr JxlPixelFormat kRgba{4, JXL_TYPE_UINT8, JXL_NATIVE_ENDIAN, 0};
    RgbaImage out;
    // libjxl has read what is before `begin`, and has been given what is before `end`.
    std::size_t begin = 0, end = 0;
    for (;;) {
        switch (JxlDecoderProcessInput(decoder.get())) {
            case JXL_DEC_NEED_MORE_INPUT:
                begin = end - JxlDecoderReleaseInput(decoder.get());
                if (cancel.cancelled()) {
                    return imageError(ImageErrorKind::Cancelled, "cancelled");
                }
                if (end == bytes.size()) {
                    return failed(memory, "it ends too early");
                }
                end = std::min(bytes.size(), end + kPieceBytes);
                if (JxlDecoderSetInput(decoder.get(), data(bytes) + begin, end - begin) != JXL_DEC_SUCCESS) {
                    return failed(memory, "its data");
                }
                if (end == bytes.size()) {
                    JxlDecoderCloseInput(decoder.get());
                }
                break;
            case JXL_DEC_BASIC_INFO: {
                JxlBasicInfo info;
                if (JxlDecoderGetBasicInfo(decoder.get(), &info) != JXL_DEC_SUCCESS) {
                    return failed(memory, "its header");
                }
                out.size = {static_cast<int>(info.xsize), static_cast<int>(info.ysize)};
                out.hasAlpha = info.alpha_bits > 0;
                break;
            }
            case JXL_DEC_COLOR_ENCODING: {
                // Only for pictures that were stored in the format's own colours; the others stay as they are, like a JPEG's.
                JxlColorEncoding srgb{};
                srgb.color_space = JXL_COLOR_SPACE_RGB;
                srgb.white_point = JXL_WHITE_POINT_D65;
                srgb.primaries = JXL_PRIMARIES_SRGB;
                srgb.transfer_function = JXL_TRANSFER_FUNCTION_SRGB;
                srgb.rendering_intent = JXL_RENDERING_INTENT_RELATIVE;
                (void)JxlDecoderSetPreferredColorProfile(decoder.get(), &srgb);
                break;
            }
            case JXL_DEC_NEED_IMAGE_OUT_BUFFER: {
                std::size_t size = 0;
                if (JxlDecoderImageOutBufferSize(decoder.get(), &kRgba, &size) != JXL_DEC_SUCCESS ||
                    size != core::rgbaBytes(out.size)) {
                    return failed(memory, "its size");
                }
                if (size > memory.left) {
                    memory.refused = true;
                    return failed(memory, "");
                }
                memory.left -= size;
                out.pixels.resize(size);
                if (JxlDecoderSetImageOutBuffer(decoder.get(), &kRgba, out.pixels.data(), size) != JXL_DEC_SUCCESS) {
                    return failed(memory, "its pixels");
                }
                break;
            }
            case JXL_DEC_FULL_IMAGE: return out;
            default: return failed(memory, "its data");
        }
    }
}

}  // namespace snx::image::detail
