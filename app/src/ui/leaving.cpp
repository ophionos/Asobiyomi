#include "leaving.hpp"

#include <borealis.hpp>
#ifdef __SWITCH__
#include <switch.h>
extern "C" const char* asobi_own_file(void); // switch/nx.c
#endif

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

static bool again = false;
// The other program, and what it is started with.
static std::string other, otherStart;

bool canRestart()
{
#ifdef __SWITCH__
    return envHasNextLoad() && asobi_own_file();
#else
    return false;
#endif
}

void restart()
{
    again = canRestart();
    brls::Application::quit();
}

bool startOther(const std::string& program, const std::string& argument)
{
#ifdef __SWITCH__
    if (!envHasNextLoad())
        return false;
#endif
    other      = program;
    otherStart = "\"" + program + "\" \"" + argument + "\"";
    brls::Application::quit();
    return true;
}

void startNext()
{
#ifdef __SWITCH__
    if (!other.empty())
    {
        envSetNextLoad(other.c_str(), otherStart.c_str());
        return;
    }
    if (!again)
        return;
    std::string file = asobi_own_file();
    // An update that the version before made starts the new one, not itself (crates/asobi-core/src/own_file.rs).
    const std::string before = "-before-update.nro";
    if (file.size() > before.size() && file.compare(file.size() - before.size(), before.size(), before) == 0)
        file = file.substr(0, file.size() - before.size()) + ".nro";
    // The loader takes the name of the program from its first argument.
    envSetNextLoad(file.c_str(), ("\"" + file + "\"").c_str());
#endif
}

} // namespace leaving
