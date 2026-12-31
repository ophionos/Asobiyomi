#include <algorithm>
#include <borealis.hpp>

namespace brls
{

static constexpr float SECONDS = 4;
static constexpr float HURRIED = 1.5f; // when another one waits
static constexpr float WIDTH   = 800;

void NotificationManager::frame(FrameContext* ctx)
{
    if (waiting.empty())
        return;
    const Time now = getCPUTimeUsec();
    if (since == 0)
        since = now;
    const float age = static_cast<float>(now - since) / 1000000.0f;
    const float limit = waiting.size() > 1 ? HURRIED : SECONDS;
    if (age > limit)
    {
        waiting.pop_front();
        since = 0;
        return;
    }
    const float fade = std::min({ 1.0f, age / 0.15f, (limit - age) / 0.3f });

    NVGcontext* vg = ctx->vg;
    float bounds[4];
    nvgSave(vg);
    nvgFontFaceId(vg, Application::getDefaultFont());
    nvgFontSize(vg, 22);
    nvgTextLineHeight(vg, 1.3f);
    nvgTextAlign(vg, NVG_ALIGN_LEFT | NVG_ALIGN_TOP);
    nvgTextBoxBounds(vg, 0, 0, WIDTH, waiting.front().c_str(), nullptr, bounds);
    const float width = bounds[2] - bounds[0], height = bounds[3] - bounds[1];
    const float x = (Application::contentWidth - width) / 2, y = Application::contentHeight - 110 - height;
    nvgBeginPath(vg);
    nvgRoundedRect(vg, x - 28, y - 16, width + 56, height + 32, 10);
    nvgFillColor(vg, nvgRGBAf(0.1f, 0.1f, 0.12f, 0.94f * fade));
    nvgFill(vg);
    nvgStrokeColor(vg, nvgRGBAf(1, 1, 1, 0.25f * fade));
    nvgStroke(vg);
    nvgFillColor(vg, nvgRGBAf(1, 1, 1, fade));
    nvgTextBox(vg, x - bounds[0], y - bounds[1], WIDTH, waiting.front().c_str(), nullptr);
    nvgRestore(vg);
}

} // namespace brls
