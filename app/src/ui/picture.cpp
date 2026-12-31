// Adapted from suwayomi-nx's CoverImage (Apache-2.0).
#include "picture.hpp"

#include <algorithm>
#include <deque>

// Decoded, but not handed to the graphics chip yet. borealis waits for the chip each time, so a new row of covers at once would be a
// frame that everyone sees.
static std::deque<std::pair<Picture*, snx::image::ImagePtr>> waiting;

static void forget(Picture* picture)
{
    waiting.erase(std::remove_if(waiting.begin(), waiting.end(), [picture](const auto& w) { return w.first == picture; }), waiting.end());
}

void Picture::poll()
{
    if (waiting.empty())
        return;
    const auto [picture, decoded] = waiting.front();
    waiting.pop_front();
    picture->put(decoded);
}

Picture::Picture(float width, float height)
    : width(width)
    , height(height)
{
    setWidth(width);
    setHeight(height);
    setCornerRadius(4);
    setClipsToBounds(true);
    setBackgroundColor(brls::Application::getTheme()["asobi/placeholder"]);
    image = new brls::Image();
    image->setWidth(width);
    image->setHeight(height);
    image->setScalingType(brls::ImageScalingType::FILL);
    image->setFreeTexture(true);
    addView(image);
}

Picture::~Picture()
{
    cancel.cancel();
    forget(this);
}

void Picture::show(const std::string& name)
{
    if (name == this->name)
        return;
    this->name = name;
    cancel.cancel();
    forget(this);
    image->clear();
    lease.reset();
    if (name.empty())
        return;
    const float scale = std::max(1.0f, brls::Application::windowScale);
    const snx::core::ImageSize box { static_cast<int>(width * scale), static_cast<int>(height * scale) };
    constexpr auto KIND = snx::image::ImageKind::Cover;
    if (auto ready = images::loader().cached(name, box, KIND))
    {
        waiting.emplace_back(this, ready);
        return;
    }
    cancel = snx::net::CancelToken();
    images::loader().load({ name, box, snx::net::Priority::Interactive, KIND, false }, cancel, [this](const auto& result) {
        if (result.ok())
            waiting.emplace_back(this, result.value());
    });
}

void Picture::resize(float width, float height)
{
    if (width == this->width && height == this->height)
        return;
    show("");
    this->width  = width;
    this->height = height;
    setWidth(width);
    setHeight(height);
    image->setWidth(width);
    image->setHeight(height);
}

void Picture::put(const snx::image::ImagePtr& decoded)
{
    // At this size there is always one tile.
    const auto& tile = decoded->tiles()[0];
    snx::image::TextureLease lease(images::textures(), snx::image::TextureBudget::bytesFor(tile));
    if (!lease.ok())
        return;
    std::vector<uint8_t> scratch;
    const uint8_t* pixels = decoded->tilePixels(0, scratch);
    const int texture     = nvgCreateImageRGBA(brls::Application::getNVGContext(), tile.width, tile.height, 0, pixels);
    if (texture == 0)
        return;
    image->clear();
    this->lease = std::move(lease);
    image->innerSetImage(texture);
}
