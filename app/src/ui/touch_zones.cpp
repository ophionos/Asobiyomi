#include "touch_zones.hpp"

#include <algorithm>
#include <borealis.hpp>
#include <vector>

#include "../screens/screen.hpp"
#include "../settings.hpp"

using namespace brls::literals;
using namespace snx::core;

namespace touch_zones
{

static std::string keyOf(bool strip) { return strip ? "reader_strip_touch" : "reader_touch"; }

TapRules chosen(bool strip)
{
    const auto one = [](const std::string& key, int last) {
        const int value = settings::get(key, 0).get<int>();
        return value >= 0 && value <= last ? value : 0;
    };
    return { static_cast<TapLayout>(one(keyOf(strip), 5)), static_cast<TapSwap>(one(keyOf(strip) + "_swap", 3)), strip };
}

std::string name(TapRules rules)
{
    static const char* const NAMES[] = { "", "l_shape", "reader", "edges", "sides", "off" };
    const char* name = rules.layout == TapLayout::Standard ? (rules.strip ? "ends" : "sides") : NAMES[static_cast<int>(rules.layout)];
    return brls::getStr("settings/reader_touch/" + std::string(name));
}

// The screen, small, with a word in each zone, or an arrow where it is a side that counts.
class Picture : public brls::View
{
  public:
    Picture(TapRules rules, const TapSwap& swap)
        : rules(rules)
        , swap(swap)
    {
        setDimensions(224, 126);
        setMarginRight(24);
    }

    void draw(NVGcontext* vg, float x, float y, float width, float height, brls::Style, brls::FrameContext*) override
    {
        static constexpr int CELLS = 30; // all borders are at 30 % or at a third
        rules.swap                 = swap;
        const auto zoneAt          = [this](int column, int row) {
            return tapZone(rules, { (column + 0.5f) / CELLS, (row + 0.5f) / CELLS }, { 1, 1 });
        };
        brls::Theme theme     = brls::Application::getTheme();
        const NVGcolor strong = theme["brls/accent"], line = theme["asobi/faint"];
        // Row by row: what is the same side by side is one rectangle.
        for (int row = 0; row < CELLS; row++)
            for (int column = 0; column < CELLS;)
            {
                const TapZone zone = zoneAt(column, row);
                int end            = column;
                while (end < CELLS && zoneAt(end, row) == zone)
                    end++;
                if (zone != TapZone::Menu)
                {
                    NVGcolor color = strong;
                    color.a        = zone == TapZone::On || zone == TapZone::Right ? 0.45f : 0.18f;
                    const float from = std::round(y + height * row / CELLS), to = std::round(y + height * (row + 1) / CELLS);
                    nvgBeginPath(vg);
                    nvgRect(vg, std::round(x + width * column / CELLS), from, std::round(width * (end - column) / CELLS), to - from);
                    nvgFillColor(vg, a(color));
                    nvgFill(vg);
                }
                column = end;
            }
        nvgBeginPath(vg);
        nvgRect(vg, x, y, width, height);
        nvgStrokeColor(vg, a(line));
        nvgStrokeWidth(vg, 2);
        nvgStroke(vg);

        // A word where a zone is widest.
        nvgFontFaceId(vg, brls::Application::getDefaultFont());
        nvgFontSize(vg, 18);
        nvgTextAlign(vg, NVG_ALIGN_CENTER | NVG_ALIGN_MIDDLE);
        nvgFillColor(vg, a(theme["brls/text"]));
        const auto say = [&](TapZone zone, float cx, float cy) {
            const char* word = zone == TapZone::Menu ? "menu" : zone == TapZone::Back ? "back" : "on";
            const std::string text = zone == TapZone::Left ? "\u2190" : zone == TapZone::Right ? "\u2192" : brls::getStr("settings/reader_touch/" + std::string(word));
            nvgText(vg, x + width * cx, y + height * cy, text.c_str(), nullptr);
        };
        // In the nine thirds, one word for those that hang together in a row, and none below the same one.
        for (int row = 0; row < 3; row++)
            for (int column = 0; column < 3;)
            {
                const TapZone zone = zoneAt(column * 10 + 5, row * 10 + 5);
                int end            = column;
                while (end < 3 && zoneAt(end * 10 + 5, row * 10 + 5) == zone)
                    end++;
                // The height over which this stays as it is.
                int last = row;
                const auto same = [&](int other) {
                    for (int c = std::max(0, column - 1); c < std::min(3, end + 1); c++)
                        if ((zoneAt(c * 10 + 5, other * 10 + 5) == zone) != (c >= column && c < end))
                            return false;
                    return true;
                };
                while (last + 1 < 3 && same(last + 1))
                    last++;
                if (row == 0 || !same(row - 1))
                    say(zone, (column + end) / 6.0f, (row + last + 1) / 6.0f);
                column = end;
            }
    }

  private:
    TapRules rules;
    const TapSwap& swap;
};

class ZonesScreen : public brls::Activity
{
  public:
    ZonesScreen(bool strip, std::function<void()> changed)
        : strip(strip)
        , swap(chosen(strip).swap)
        , changed(std::move(changed))
    {
    }

    brls::View* createContentView() override
    {
        brls::Box* box;
        brls::ScrollingFrame* scroll = column(box);
        const TapLayout now          = chosen(strip).layout;
        for (int i = 0; i <= static_cast<int>(TapLayout::Off); i++)
        {
            const TapRules rules { static_cast<TapLayout>(i), TapSwap::None, strip };
            // For pages it is the usual one.
            if (rules.layout == TapLayout::Sides && !strip)
                continue;
            auto* row = cell(name(rules), rules.layout == now ? "\uE86C" : "", [this, i] {
                settings::set(keyOf(strip), i);
                brls::Application::popActivity(brls::TransitionAnimation::FADE, changed);
            });
            row->setHeight(150);
            row->addView(new Picture(rules, swap), 0);
            box->addView(row);
            if (rules.layout == now)
                first = row;
        }
        auto* other = new brls::SelectorCell();
        std::vector<std::string> names;
        for (const char* one : { "none", "sideways", "up_down", "both" })
            names.push_back(brls::getStr("settings/reader_touch/swap_" + std::string(one)));
        other->init("settings/reader_touch/swap"_i18n, names, static_cast<int>(swap), [this](int which) {
            swap = static_cast<TapSwap>(which);
            settings::set(keyOf(strip) + "_swap", which);
            changed();
        });
        other->setMinHeight(72);
        box->addView(other);
        auto* frame = new brls::AppletFrame(scroll);
        frame->setTitle(strip ? "settings/reader_strip_touch"_i18n : "settings/reader_touch/title"_i18n);
        return frame;
    }
    void onContentAvailable() override
    {
        core::log(strip ? "menu: touch zones of a strip" : "menu: touch zones");
        if (first)
            brls::Application::giveFocus(first);
    }

  private:
    bool strip;
    TapSwap swap;
    std::function<void()> changed;
    brls::View* first = nullptr;
};

void choose(bool strip, std::function<void()> changed)
{
    brls::Application::pushActivity(new ZonesScreen(strip, std::move(changed)));
}

} // namespace touch_zones
