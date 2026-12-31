#include "page_slider.hpp"

namespace math = snx::core;

static constexpr float KNOB = 13; // also what is left free at both ends

void PageSlider::show(int page, int count, math::ReadingDirection direction)
{
    this->page      = page;
    this->count     = count;
    this->direction = direction;
}

int PageSlider::pageAt(float x)
{
    return math::sliderPage((x - KNOB) / std::max(1.0f, getWidth() - 2 * KNOB), count, direction);
}

void PageSlider::draw(NVGcontext* vg, float x, float y, float width, float height, brls::Style, brls::FrameContext*)
{
    const float left = x + KNOB, length = width - 2 * KNOB, middle = y + height / 2;
    const float knob = left + length * math::sliderShare(page, count, direction);
    const float from = direction == math::ReadingDirection::RightToLeft ? left + length : left; // where the chapter begins
    const auto line  = [&](float a, float b, NVGcolor color) {
        nvgBeginPath(vg);
        nvgRoundedRect(vg, std::min(a, b), middle - 3, std::abs(b - a), 6, 3);
        nvgFillColor(vg, this->a(color));
        nvgFill(vg);
    };
    line(left, left + length, nvgRGB(95, 95, 102));
    // The bars are dark in both looks, so the pale accent (D50) in both.
    const NVGcolor accent = brls::Theme::getDarkTheme()["brls/accent"];
    if (count > 1)
        line(from, knob, accent);
    nvgBeginPath(vg);
    nvgCircle(vg, knob, middle, KNOB);
    nvgFillColor(vg, this->a(count > 1 ? accent : nvgRGB(95, 95, 102)));
    nvgFill(vg);
}
