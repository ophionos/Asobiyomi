#include "tab_row.hpp"

#include <algorithm>

#include "ui/TextFit.hpp"

static constexpr float FONT = 20, HEIGHT = 72, SPACE = 48, GAP = 8, LONGEST = 280, KEY = 60;

class TabRow::Tab : public brls::Box
{
  public:
    explicit Tab(std::function<void()> run)
        : Box(brls::Axis::ROW)
    {
        // As high as a finger needs; what is seen of it is lower.
        setHeight(HEIGHT);
        setAlignItems(brls::AlignItems::CENTER);
        setMarginRight(GAP);
        addView(shape = new brls::Box());
        shape->setHeight(48);
        shape->setCornerRadius(6);
        shape->setAlignItems(brls::AlignItems::CENTER);
        shape->setJustifyContent(brls::JustifyContent::CENTER);
        shape->addView(text = new brls::Label());
        text->setFontSize(FONT);
        text->setSingleLine(true);
        addGestureRecognizer(new brls::TapGestureRecognizer(this, run));
    }

    void show(const std::string& name, float width, bool open)
    {
        brls::Theme theme = brls::Application::getTheme();
        setWidth(width);
        shape->setWidth(width);
        shape->setBackgroundColor(open ? theme["brls/accent"] : nvgRGBA(0, 0, 0, 0));
        shape->setBorderThickness(open ? 0 : 1.5f);
        shape->setBorderColor(theme["asobi/faint"]);
        text->setText(name);
        text->setTextColor(theme[open ? "brls/button/primary_enabled_text" : "brls/text"]);
    }

  private:
    brls::Box* shape;
    brls::Label* text;
};

TabRow::TabRow()
    : Box(brls::Axis::ROW)
{
    setAlignItems(brls::AlignItems::CENTER);
    setMargins(8, 24, 0, 28);
    const auto key = [this](const char* sign, int by) {
        auto* label = new brls::Label();
        label->setText(sign);
        label->setFontSize(26);
        label->setWidth(KEY);
        label->setHeight(HEIGHT);
        label->setHorizontalAlign(brls::HorizontalAlign::CENTER);
        label->setVerticalAlign(brls::VerticalAlign::CENTER);
        label->addGestureRecognizer(new brls::TapGestureRecognizer(label, [this, by] {
            if (onStep)
                onStep(by);
        }));
        return label;
    };
    addView(left = key("\uE0E4", -1)); // L
    addView(inside = new brls::Box(brls::Axis::ROW));
    addView(right = key("\uE0E5", 1)); // R
    setVisibility(brls::Visibility::GONE);
}

void TabRow::show(std::vector<std::string> names, size_t open)
{
    this->names = std::move(names);
    this->open  = open;
    setVisibility(this->names.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    arrange();
}

void TabRow::rest(bool on)
{
    resting = on;
    setAlpha(on ? 0.4f : 1);
}

void TabRow::onLayout()
{
    Box::onLayout();
    if (getWidth() == arranged || names.empty())
        return;
    // Not while the screen is being laid out.
    brls::sync([this, there = std::weak_ptr<bool>(alive)] {
        if (!there.expired())
            arrange();
    });
}

void TabRow::arrange()
{
    arranged = getWidth();
    if (names.empty() || arranged <= 0)
        return;
    const int font = brls::Application::getDefaultFont();
    std::vector<std::string> texts;
    std::vector<float> widths;
    for (const std::string& name : names)
    {
        texts.push_back(snx::ui::fitLines(name, LONGEST, font, FONT, 1, 1).text);
        widths.push_back(snx::ui::textWidth(texts.back(), font, FONT) + SPACE);
    }
    // From the open one outwards, as long as there is room.
    const float room = arranged - 2 * KEY;
    size_t first = open, last = open;
    float all = widths[open] + GAP;
    for (bool more = true; more;)
    {
        more = false;
        if (last + 1 < names.size() && all + widths[last + 1] + GAP <= room)
        {
            all += widths[++last] + GAP;
            more = true;
        }
        if (first > 0 && all + widths[first - 1] + GAP <= room)
        {
            all += widths[--first] + GAP;
            more = true;
        }
    }
    while (tabs.size() < last - first + 1)
    {
        tabs.push_back(new Tab([this, place = tabs.size()] {
            if (!resting && onSelect && from + place < names.size())
                onSelect(from + place);
        }));
        inside->addView(tabs.back());
    }
    from = first;
    for (size_t i = 0; i < tabs.size(); i++)
    {
        const bool there = first + i <= last;
        tabs[i]->setVisibility(there ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
        if (there)
            tabs[i]->show(texts[first + i], widths[first + i], first + i == open);
    }
    // Pale when nothing comes on that side.
    left->setAlpha(open > 0 ? 1 : 0.3f);
    right->setAlpha(open + 1 < names.size() ? 1 : 0.3f);
}
