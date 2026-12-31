// AVIF through libavif and dav1d. Ours, not from suwayomi-nx (W224). Full size only: AV1 can't decode at a smaller one. Of an animation
// the first picture shows.

#include <cstddef>
#include <memory>
#include <new>
#include <string>

#include <avif/avif.h>

#include "image/Decoders.hpp"

namespace snx::image::detail {

namespace {

using Decoder = std::unique_ptr<avifDecoder, decltype(&avifDecoderDestroy)>;

ImageError broken(avifResult result) {
    if (result == AVIF_RESULT_OUT_OF_MEMORY) {
        return imageError(ImageErrorKind::TooLarge, "not enough memory to decode the AVIF");
    }
    return imageError(ImageErrorKind::Corrupt, std::string("broken AVIF: ") + avifResultToString(result));
}

// Opened, with its header read. It keeps looking at `bytes`.
Decoder open(std::string_view bytes, avifResult& result) {
    Decoder decoder(avifDecoderCreate(), avifDecoderDestroy);
    if (!decoder) {
        result = AVIF_RESULT_OUT_OF_MEMORY;
        return decoder;
    }
    // Several pictures are decoded at once already.
    decoder->maxThreads = 1;
    decoder->ignoreExif = AVIF_TRUE;
    decoder->ignoreXMP = AVIF_TRUE;
    // Files that break small rules can be shown all the same.
    decoder->strictFlags = AVIF_STRICT_DISABLED;
    result = avifDecoderSetIOMemory(decoder.get(), reinterpret_cast<const std::uint8_t*>(bytes.data()), bytes.size());
    if (result == AVIF_RESULT_OK) {
        result = avifDecoderParse(decoder.get());
    }
    return decoder;
}

}  // namespace

ImageResultOf<ImageHeader> avifHeader(std::string_view bytes) {
    avifResult result = AVIF_RESULT_OK;
    const Decoder decoder = open(bytes, result);
    if (result != AVIF_RESULT_OK) {
        return broken(result);
    }
    const avifImage& image = *decoder->image;
    ImageHeader header;
    header.format = ImageFormat::Avif;
    header.size = {static_cast<int>(image.width), static_cast<int>(image.height)};
    header.hasAlpha = decoder->alphaPresent != AVIF_FALSE;
    // The planes, beside the pixels made of them.
    const std::uint64_t planes = (image.yuvFormat == AVIF_PIXEL_FORMAT_YUV444 ? 3 : 2) + (header.hasAlpha ? 1 : 0);
    header.extraDecodeBytes = std::uint64_t{image.width} * image.height * planes * (image.depth > 8 ? 2 : 1);
    return header;
}

ImageResultOf<RgbaImage> decodeAvif(std::string_view bytes, const net::CancelToken& cancel) {
    avifResult result = AVIF_RESULT_OK;
    const Decoder decoder = open(bytes, result);
    if (result == AVIF_RESULT_OK) {
        result = avifDecoderNextImage(decoder.get());
    }
    if (result != AVIF_RESULT_OK) {
        return broken(result);
    }
    if (cancel.cancelled()) {
        return imageError(ImageErrorKind::Cancelled, "cancelled");
    }
    RgbaImage out;
    out.size = {static_cast<int>(decoder->image->width), static_cast<int>(decoder->image->height)};
    out.hasAlpha = decoder->alphaPresent != AVIF_FALSE;
    out.pixels.resize(core::rgbaBytes(out.size));
    avifRGBImage rgb;
    avifRGBImageSetDefaults(&rgb, decoder->image);
    rgb.format = AVIF_RGB_FORMAT_RGBA;
    rgb.depth = 8;
    rgb.maxThreads = 1;
    rgb.pixels = out.pixels.data();
    rgb.rowBytes = static_cast<std::uint32_t>(out.size.width) * 4;
    result = avifImageYUVToRGB(decoder->image, &rgb);
    if (result != AVIF_RESULT_OK) {
        return broken(result);
    }
    return out;
}

}  // namespace snx::image::detail
