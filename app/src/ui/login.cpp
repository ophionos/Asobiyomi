#include "login.hpp"

#include <borealis.hpp>
#include <filesystem>

#include "../asobi_core.h"
#include "popups.hpp"
#include "words.hpp"

#ifdef __SWITCH__
extern "C" int asobi_full_memory(void);
extern "C" unsigned asobi_browser(const char* url, int (*state)(void));
#endif

using namespace brls::literals;

namespace login
{

static bool on = false;

void start(const std::string& folder)
{
    std::error_code error;
    on = std::filesystem::exists(folder + "/login", error);
}

bool offered()
{
    return on;
}

// Waits until the console's browser has closed. False if it never opened the page.
static bool show(const std::string& url)
{
#ifdef __SWITCH__
    // Its result says little: an error may come although all went well. What the page's server saw counts.
    const unsigned result = asobi_browser(url.c_str(), asobi_login_state);
    core::log("the console's browser has closed: " + fmt::format("{:#x}", result));
    return asobi_login_state() != 0;
#else
    brls::Application::getPlatform()->openBrowser(url);
    return true;
#endif
}

void open(core::Requests& requests, int64_t source, std::function<void()> done)
{
#ifdef __SWITCH__
    if (!asobi_full_memory())
    {
        popups::inform("login/over_a_game"_i18n);
        return done();
    }
#endif
    const auto id = std::make_shared<uint64_t>(0);
    *id = requests.send({ { "request", "login" }, { "source", source }, { "done", "login/done"_i18n } }, [&requests, id, done](const core::Json& event) {
        const std::string kind = event.value("event", "");
        if (kind == "part")
        {
            core::log("login: the browser opens");
            if (!show(event["url"]))
                popups::message("login/no_browser"_i18n);
#ifdef __SWITCH__
            // The user closed it without the page's button. The core keeps what came until then, and says nothing more.
            if (asobi_login_state() != 2)
            {
                requests.cancel(*id);
                done();
            }
#endif
            return;
        }
        if (kind == "error")
            popups::message(words::problem(event).title);
        core::log("login: over");
        done();
    });
}

} // namespace login
