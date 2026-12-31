#include "status.hpp"

#include "../incognito.hpp"
#include "words.hpp"

using namespace brls::literals;

bool isInside(brls::View* view, const brls::View* parent)
{
    for (; view; view = view->getParent())
        if (view == parent)
            return true;
    return false;
}

StatusView::StatusView()
{
    setAxis(brls::Axis::COLUMN);
    setJustifyContent(brls::JustifyContent::CENTER);
    setAlignItems(brls::AlignItems::CENTER);
    setGrow(1);
    setPadding(30, 60, 30, 60);
    // So that the buttons of the screen work while there is nothing else to focus.
    setFocusable(true);
    setHideHighlight(true);
    setHideClickAnimation(true);

    title = new brls::Label();
    title->setFontSize(26);
    title->setHorizontalAlign(brls::HorizontalAlign::CENTER);
    addView(title);
    text = new brls::Label();
    text->setFontSize(20);
    text->setMarginTop(14);
    text->setHorizontalAlign(brls::HorizontalAlign::CENTER);
    addView(text);
    const auto add = [this](std::function<void()>& run, const brls::ButtonStyle* style, float top) {
        auto* button = new brls::Button();
        button->setStyle(style);
        button->setMarginTop(top);
        button->setMinWidth(280);
        button->setHeight(72);
        button->setFontSize(22);
        button->registerClickAction([&run](brls::View*) {
            // A copy: it may show something else here at once.
            const auto action = run;
            if (action)
                action();
            return true;
        });
        addView(button);
        return button;
    };
    button = add(run, &brls::BUTTONSTYLE_PRIMARY, 28);
    second = add(runSecond, &brls::BUTTONSTYLE_BORDERED, 14);
    show("", "", "", nullptr);
}

void StatusView::show(const std::string& title, const std::string& text, const std::string& action, std::function<void()> run)
{
    this->run = std::move(run);
    this->title->setText(title);
    this->text->setText(text);
    this->text->setVisibility(text.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    const bool had = isInside(brls::Application::getCurrentFocus(), this);
    second->setVisibility(brls::Visibility::GONE);
    if (action.empty())
    {
        if (had)
            brls::Application::giveFocus(this);
        button->setVisibility(brls::Visibility::GONE);
        return;
    }
    button->setText(action);
    button->setVisibility(brls::Visibility::VISIBLE);
    if (had)
        brls::Application::giveFocus(button);
}

void StatusView::loading()
{
    show("status/loading"_i18n, "", "", nullptr);
}

void StatusView::error(const std::string& where, const core::Json& event, std::function<void()> retry)
{
    const words::Problem problem = words::problem(event);
    core::log(where + ": error " + event.value("error", "") + " " + incognito::named(problem.detail));
    // Before the call: std::move in the same call may empty it first.
    const std::string action = retry ? "status/retry"_i18n : "";
    show(problem.title, problem.detail, action, std::move(retry));
}

void StatusView::message(const std::string& title, const std::string& text, const std::string& action, std::function<void()> run)
{
    show(title, text, action, std::move(run));
}

void StatusView::also(const std::string& action, std::function<void()> run)
{
    runSecond = std::move(run);
    second->setText(action);
    second->setVisibility(brls::Visibility::VISIBLE);
}

brls::View* StatusView::getDefaultFocus()
{
    // Hidden while another screen had the focus: this one gets it back when that screen closes, and must pass it on. Otherwise
    // the focus would stay on a view that is about to be deleted.
    if (getVisibility() != brls::Visibility::VISIBLE)
        return instead ? instead->getDefaultFocus() : nullptr;
    return button->getVisibility() == brls::Visibility::VISIBLE ? static_cast<brls::View*>(button) : this;
}

Switcher::Switcher(brls::View* content)
    : statusView(new StatusView())
    , content(content)
{
    setAxis(brls::Axis::COLUMN);
    setGrow(1);
    addView(statusView);
    statusView->instead = content;
    content->setGrow(1);
    content->setVisibility(brls::Visibility::GONE);
    addView(content);
}

void Switcher::draw(NVGcontext* vg, float x, float y, float width, float height, brls::Style style, brls::FrameContext* ctx)
{
    // The other way round: a row of the hidden list got the focus back.
    if (content->getVisibility() != brls::Visibility::VISIBLE && isInside(brls::Application::getCurrentFocus(), content))
        brls::Application::giveFocus(statusView);
    brls::Box::draw(vg, x, y, width, height, style, ctx);
}

void Switcher::swap(brls::View* from, brls::View* to)
{
    if (to->getVisibility() == brls::Visibility::VISIBLE)
        return;
    const bool had = isInside(brls::Application::getCurrentFocus(), from);
    from->setVisibility(brls::Visibility::GONE);
    to->setVisibility(brls::Visibility::VISIBLE);
    // Only now: a hidden view refuses the focus.
    if (had)
        brls::Application::giveFocus(to);
}

void Switcher::showContent()
{
    swap(statusView, content);
}

StatusView* Switcher::status()
{
    swap(content, statusView);
    return statusView;
}
