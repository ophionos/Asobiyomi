#include "leaving.hpp"

#include <borealis.hpp>

#include "popups.hpp"

using namespace brls::literals;

namespace leaving
{

static bool has(brls::View* view, brls::ControllerButton button)
{
    for (const auto& action : view->getActions())
        if (action->getType() == brls::ACTION_GAMEPAD && action->getButton() == button)
            return true;
    return false;
}

static brls::View* root(brls::View* view)
{
    while (view->getParent())
        view = view->getParent();
    return view;
}

void ask()
{
    popups::ask("hints/exit_hint"_i18n, "hints/exit"_i18n, [] { brls::Application::quit(); });
    // The question has the focus now. Pressed again, + must neither answer it nor ask twice.
    root(brls::Application::getCurrentFocus())->registerAction("", brls::BUTTON_START, [](brls::View*) { return true; }, true);
}

void usePlus()
{
    // Not borealis's setGlobalQuit: that one closes the app at once (D51). Whatever opens takes the focus, also borealis's own menus.
    brls::Application::getGlobalFocusChangeEvent()->subscribe([](brls::View* view) {
        if (!view)
            return;
        view = root(view);
        if (!has(view, brls::BUTTON_START))
            view->registerAction("hints/exit"_i18n, brls::BUTTON_START, [](brls::View*) {
                ask();
                return true;
            });
    });
}

} // namespace leaving
