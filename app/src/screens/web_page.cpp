#include "web_page.hpp"

#include <chrono>
#include <filesystem>

#include "../asobi_core.h"
#include "../settings.hpp"
#include "../ui/leaving.hpp"
#include "../ui/qr.hpp"

#ifdef __SWITCH__
extern "C" int asobi_full_memory(void);
extern "C" unsigned asobi_browser(const char* url, int (*state)(void));
#endif

using namespace brls::literals;

namespace
{

// The console's browser needs the memory of a game.
bool hasBrowser()
{
#ifdef __SWITCH__
    return asobi_full_memory();
#else
    return true;
#endif
}

// On the console, waits until the browser has closed. False if it never opened the page. `ours`: a page of the relay, which knows that.
bool launch(const std::string& url, bool ours)
{
    core::log(ours ? "login: the browser opens" : "web page: the browser opens");
#ifdef __SWITCH__
    const auto start = std::chrono::steady_clock::now();
    // Its result says little: an error may come although all went well.
    const unsigned result = asobi_browser(url.c_str(), ours ? asobi_login_state : nullptr);
    core::log("the console's browser has closed: " + fmt::format("{:#x}", result));
    // Nobody closes a page this fast.
    return ours ? asobi_login_state() != 0 : std::chrono::steady_clock::now() - start > std::chrono::seconds(2);
#else
    brls::Application::getPlatform()->openBrowser(url);
    return true;
#endif
}

// A video player that the user installed, or nothing. It is a program of its own: https://github.com/averne/SwitchWave
std::string player()
{
#ifdef __SWITCH__
    for (const char* file : { "sdmc:/switch/SwitchWave/SwitchWave.nro", "sdmc:/switch/SwitchWave.nro" })
    {
        std::error_code none;
        if (std::filesystem::exists(file, none))
            return file;
    }
    return "";
#else
    return "a browser";
#endif
}

class WebPageScreen : public Screen
{
  public:
    WebPageScreen(Json what, bool keep, std::function<void()> done)
        : Screen("web/title"_i18n)
        , what(std::move(what))
        , keep(keep)
        , done(std::move(done))
    {
    }

    brls::View* content() override
    {
        auto* row = new brls::Box(brls::Axis::ROW);
        row->setAlignItems(brls::AlignItems::CENTER);
        row->setPadding(20, 60, 20, 60);
        row->addView(code = new QrView(380));
        auto* side = new brls::Box(brls::Axis::COLUMN);
        side->setGrow(1);
        side->setShrink(1);
        side->setMarginLeft(50);
        side->setAlignItems(brls::AlignItems::STRETCH);
        const auto text = [side](const std::string& words, float size, float below) {
            auto* label = new brls::Label();
            label->setText(words);
            label->setFontSize(size);
            label->setMarginBottom(below);
            side->addView(label);
            return label;
        };
        scan    = text("web/scan"_i18n, 24, 14);
        address = text("", 20, 26);
        address->setTextColor(brls::Application::getTheme()["asobi/faint"]);
        note = text("", 20, 26);
        here = new brls::Button();
        here->setStyle(&brls::BUTTONSTYLE_PRIMARY);
        here->setFontSize(22);
        here->registerClickAction([this](brls::View*) {
            browse();
            return true;
        });
        here->addGestureRecognizer(new brls::TapGestureRecognizer(here));
        side->addView(here);
        film = text("", 20, 14);
        film->setMarginTop(26);
        film->setVisibility(brls::Visibility::GONE);
        play = new brls::Button();
        play->setStyle(&brls::BUTTONSTYLE_PRIMARY);
        play->setFontSize(22);
        play->setText("web/play"_i18n);
        play->setVisibility(brls::Visibility::GONE);
        play->registerClickAction([this](brls::View*) {
            watch();
            return true;
        });
        play->addGestureRecognizer(new brls::TapGestureRecognizer(play));
        side->addView(play);
        // Something must have the focus, or B does nothing.
        address->setFocusable(!hasBrowser());
        address->setHideHighlight(true);
        row->addView(side);
        return place = new Switcher(row);
    }

    void onContentAvailable() override { load(); }

  private:
    void load()
    {
        place->status()->loading();
        Json request       = what;
        request["request"] = "web_page";
        requests.send(request, [this](const Json& event) {
            if (failed(event))
                return place->status()->error("web page", event, [this] { load(); });
            url        = event["address"];
            code->show(event["code"]);
            const size_t squares = event["code"].size();
            scan->setText(squares == 0 ? "web/no_code"_i18n : "web/scan"_i18n);
            constexpr size_t MOST = 160;
            address->setText(url.size() > MOST ? url.substr(0, MOST) + "…" : url);
            say(!hasBrowser() ? "web/over_a_game"_i18n : keep ? "web/keep"_i18n : "");
            core::log("screen web page: " + std::to_string(squares));
            place->showContent();
            if (!what.contains("source"))
                lookForVideo();
        });
    }

    // Afterwards, because it asks the site: the code for the phone needn't wait for it.
    void lookForVideo()
    {
        Json request       = what;
        request["request"] = "web_video";
        requests.send(request, [this](const Json& event) {
            // The page can still be opened, so a failure here says nothing new.
            if (failed(event))
                return core::log("web video: failed, " + event.value("error", ""));
            video = event.value("address", "");
            list  = event.value("list", "");
            if (video.empty())
            {
                if (event.value("refused", false))
                    tell("web/video_refused"_i18n);
                return;
            }
            const bool ready = !player().empty();
            tell(ready ? "web/video"_i18n : "web/no_player"_i18n);
            if (!ready)
                return;
            play->setVisibility(brls::Visibility::VISIBLE);
            if (!running)
                brls::Application::giveFocus(play);
        });
    }

    void tell(const std::string& words)
    {
        film->setText(words);
        film->setVisibility(brls::Visibility::VISIBLE);
    }

    void watch()
    {
        core::log("web video: the player opens");
#ifdef __SWITCH__
        if (!leaving::startOther(player(), list))
            tell("web/not_from_here"_i18n);
#else
        brls::Application::getPlatform()->openBrowser(video);
#endif
    }

    // The words above the button, and what it does now.
    void say(const std::string& words)
    {
        note->setText(words);
        note->setVisibility(words.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
        here->setText(keep ? "web/log_in"_i18n : "web/here"_i18n);
        here->setVisibility(hasBrowser() ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
    }

    void browse()
    {
        if (running)
            return;
        if (!keep)
        {
            if (!launch(url, false))
                say("web/no_browser"_i18n);
            return;
        }
        Json request       = what;
        request["request"] = "login";
        request["done"]    = "web/done"_i18n;
        running            = requests.send(request, [this](const Json& event) {
            if (event.value("event", "") == "part")
            {
                const bool opened = launch(event["url"], true);
                if (!opened)
                    say("web/no_browser"_i18n);
#ifdef __SWITCH__
                // The user closed it without the page's button. The core keeps what came until then, and says nothing more.
                if (asobi_login_state() != 2)
                {
                    requests.cancel(std::exchange(running, 0));
                    if (opened)
                        end();
                }
#endif
                return;
            }
            running = 0;
            if (!failed(event))
                return end();
            core::log("login: failed, " + event.value("error", ""));
            // A check that wants to see the site's own address. The page can still be looked at, without the app in between.
            keep = event.value("error", "") != "browser";
            say(keep ? words::problem(event).title : "web/check_failed"_i18n);
        });
    }

    void end()
    {
        core::log("login: over");
        // This screen goes, and its handlers with it.
        const auto then = done;
        brls::Application::popActivity(brls::TransitionAnimation::FADE, [then] {
            if (then)
                then();
        });
    }

    Json what;
    bool keep;
    std::function<void()> done;
    std::string url, video, list;
    uint64_t running = 0;
    Switcher* place  = nullptr;
    QrView* code     = nullptr;
    brls::Label *scan = nullptr, *address = nullptr, *note = nullptr, *film = nullptr;
    brls::Button *here = nullptr, *play = nullptr;
};

} // namespace

namespace web
{

bool offered()
{
    return settings::get(SETTING, false);
}

bool asked(const std::string& error)
{
    return error == "login" || error == "browser";
}

bool helps(const std::string& error)
{
    return offered() && (asked(error) || error == "source" || error == "empty" || error == "http" || error == "not_a_picture");
}

void open(const Json& what, bool keep, std::function<void()> done)
{
    Screen::open(new WebPageScreen(what, keep, std::move(done)));
}

void offer(StatusView* status, const Json& event, const Json& what, bool keep, std::function<void()> retry)
{
    const std::string error = event.value("error", "");
    if (!helps(error))
        return;
    const auto run = [what, keep, retry] { open(what, keep, retry); };
    if (!asked(error))
        return status->also("web/open"_i18n, run);
    // Trying again rarely helps: the browser comes first.
    const words::Problem problem = words::problem(event);
    status->message(problem.title, problem.detail, "web/open"_i18n, run);
    status->also("status/retry"_i18n, retry);
}

} // namespace web
