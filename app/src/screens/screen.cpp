#include "screen.hpp"

#include <algorithm>

bool isInFront(const brls::Activity* activity)
{
    brls::View* focus = brls::Application::getCurrentFocus();
    return focus && focus->getParentActivity() == activity;
}

void closeAll(std::function<void()> then)
{
    if (brls::Application::getActivitiesStack().size() > 1)
        brls::Application::popActivity(brls::TransitionAnimation::NONE, [then] { closeAll(then); });
    else
        then();
}

brls::ScrollingFrame* column(brls::Box*& inside)
{
    inside = new brls::Box(brls::Axis::COLUMN);
    inside->setPadding(16, 50, 40, 40);
    auto* scroll = new brls::ScrollingFrame();
    scroll->setContentView(inside);
    scroll->setScrollingBehavior(brls::ScrollingBehavior::CENTERED);
    scroll->setGrow(1);
    return scroll;
}

void paragraphs(brls::Box* box, const std::string& all)
{
    // One label for each part, and for ten lines of a long part.
    for (size_t from = 0; from < all.size();)
    {
        const size_t part = std::min(all.find("\n\n", from), all.size());
        size_t end        = from;
        for (int line = 0; line < 10 && end < part; ++line)
            end = std::min(all.find('\n', end + 1), part);
        auto* label = new brls::Label();
        label->setText(all.substr(from, end - from));
        label->setFontSize(18);
        label->setMarginBottom(end == part ? 16 : 8);
        label->setFocusable(true);
        box->addView(label);
        from = end + (end == part ? 2 : 1);
    }
}

brls::Header* heading(const std::string& text)
{
    auto* header = new brls::Header();
    header->setTitle(text);
    header->setMarginTop(22);
    header->setMarginBottom(6);
    return header;
}

brls::DetailCell* cell(const std::string& title, const std::string& detail, std::function<void()> run)
{
    auto* cell = new brls::DetailCell();
    cell->setMinHeight(72);
    cell->setText(title);
    cell->setDetailText(detail);
    cell->registerClickAction([run](brls::View*) {
        if (run)
            run();
        return true;
    });
    return cell;
}
