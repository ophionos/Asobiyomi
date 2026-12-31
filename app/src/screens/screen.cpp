#include "screen.hpp"

bool isInFront(const brls::Activity* activity)
{
    brls::View* focus = brls::Application::getCurrentFocus();
    return focus && focus->getParentActivity() == activity;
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
