// AVIF through libavif and dav1d. Ours, not from suwayomi-nx. Full size only: AV1 can't decode at a smaller one. 

#include <algorithm>
#include <cstddef>
#include <memory>
#include <new>
#include <string>
#include <utility>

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

// The picture it decoded last.
ImageResultOf<RgbaImage> pixels(const avifDecoder& decoder) {
    RgbaImage out;
    out.size = {static_cast<int>(decoder.image->width), static_cast<int>(decoder.image->height)};
    out.hasAlpha = decoder.alphaPresent != AVIF_FALSE;
    out.pixels.resize(core::rgbaBytes(out.size));
    avifRGBImage rgb;
    avifRGBImageSetDefaults(&rgb, decoder.image);
    rgb.format = AVIF_RGB_FORMAT_RGBA;
    rgb.depth = 8;
    rgb.maxThreads = 1;
    rgb.pixels = out.pixels.data();
    rgb.rowBytes = static_cast<std::uint32_t>(out.size.width) * 4;
    const avifResult result = avifImageYUVToRGB(decoder.image, &rgb);
    if (result != AVIF_RESULT_OK) {
        return broken(result);
    }
    return out;
}

class AvifFrames : public Frames {
  public:
    explicit AvifFrames(std::string_view bytes) : decoder_(open(bytes, result_)) {
        if (decoder_) {
            // Negative: without end, or not said.
            plays = decoder_->repetitionCount >= 0 ? decoder_->repetitionCount + 1 : 0;
        }
    }
    bool ok() const { return result_ == AVIF_RESULT_OK; }

    bool next(RgbaImage& picture, int& milliseconds, const net::CancelToken& cancel) override {
        if (cancel.cancelled() || avifDecoderNextImage(decoder_.get()) != AVIF_RESULT_OK) {
            return false;
        }
        auto decoded = pixels(*decoder_);
        if (!decoded.ok() || (picture.size.width > 0 && decoded.value().size != picture.size)) {
            return false;
        }
        picture = std::move(decoded).value();
        milliseconds = static_cast<int>(std::clamp(decoder_->imageTiming.duration, 0.0, 60.0) * 1000 + 0.5);
        return true;
    }
    bool rewind() override { return avifDecoderReset(decoder_.get()) == AVIF_RESULT_OK; }

  private:
    avifResult result_ = AVIF_RESULT_OK;
    Decoder decoder_;
};

}  // namespace

std::unique_ptr<Frames> avifFrames(std::string_view bytes) {
    auto frames = std::make_unique<AvifFrames>(bytes);
    return frames->ok() ? std::move(frames) : nullptr;
}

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
    header.animated = decoder->imageCount > 1;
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
    return pixels(*decoder);
}

}  // namespace snx::image::detail
