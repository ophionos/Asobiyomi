#include "web_page.hpp"

#include "../asobi_core.h"
#include "../settings.hpp"
#include "../ui/leaving.hpp"
#include "../ui/popups.hpp"
#include "../ui/qr.hpp"

#ifdef __SWITCH__
extern "C" int asobi_full_memory(void);
extern "C" unsigned asobi_browser(const char* url, int (*state)(void));
extern "C" uint64_t asobi_chromium_title(void);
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

// Opens a page of the relay. On the console, waits until the browser has closed. False if it never opened the page.
bool launch(const std::string& url)
{
    core::log("login: the browser opens");
#ifdef __SWITCH__
    // Its result says little: an error may come although all went well.
    const unsigned result = asobi_browser(url.c_str(), asobi_login_state);
    core::log("the console's browser has closed: " + fmt::format("{:#x}", result));
    return asobi_login_state() != 0;
#else
    brls::Application::getPlatform()->openBrowser(url);
    return true;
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
        const auto button = [side](const std::string& words, const std::function<void()>& run) {
            auto* made = new brls::Button();
            made->setStyle(&brls::BUTTONSTYLE_PRIMARY);
            made->setFontSize(22);
            made->setText(words);
            made->setMarginBottom(16);
            made->registerClickAction([run](brls::View*) {
                run();
                return true;
            });
            made->addGestureRecognizer(new brls::TapGestureRecognizer(made));
            side->addView(made);
            return made;
        };
        here     = button("web/log_in"_i18n, [this] { browse(); });
        chromium = button("web/chromium"_i18n, [this] { openChromium(); });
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
            chromium->setVisibility(event["chromium"] ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
            const bool trial = keep && settings::get(web::SETTING, false).get<bool>();
            offerHere(trial && hasBrowser());
            say(!keep ? "" : trial && hasBrowser() ? "web/keep"_i18n : event["chromium"] ? "web/keep_chromium"_i18n : trial ? "web/over_a_game"_i18n : "web/keep_phone"_i18n);
            core::log("screen web page: " + std::to_string(squares));
            place->showContent();
        });
    }

    // The words above the buttons.
    void say(const std::string& words)
    {
        note->setText(words);
        note->setVisibility(words.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    }

    bool hasChromium() const { return chromium->getVisibility() == brls::Visibility::VISIBLE; }

    // Whether the console's browser may be tried for a login.
    void offerHere(bool yes)
    {
        here->setVisibility(yes ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
        // Something must have the focus, or B does nothing.
        address->setFocusable(!yes && !hasChromium());
        brls::View* first = yes ? here : hasChromium() ? static_cast<brls::View*>(chromium) : address;
        if (brls::Application::getCurrentFocus() == here)
            brls::Application::giveFocus(first);
    }

    void openChromium()
    {
        if (running)
            return;
        Json request       = what;
        request["request"] = "chromium";
        request["keep"]    = keep;
        running            = requests.send(request, [this](const Json& event) {
            running = 0;
            if (failed(event))
                return say(words::problem(event).title);
            core::log("web page: Chromium opens");
#ifdef __SWITCH__
            if (const uint64_t title = asobi_chromium_title())
                leaving::startTitle(title);
            else
                say("web/chromium_ready"_i18n);
#else
            brls::Application::getPlatform()->openBrowser(url);
#endif
        });
    }

    void browse()
    {
        if (running)
            return;
        Json request       = what;
        request["request"] = "login";
        request["done"]    = "web/done"_i18n;
        running            = requests.send(request, [this](const Json& event) {
            if (event.value("event", "") == "part")
            {
                const bool opened = launch(event["url"]);
                if (!opened)
                    say(hasChromium() ? "web/use_chromium"_i18n : "web/no_browser"_i18n);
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
            // A check that wants to see the site's own address: only a browser without the app in between may pass it.
            const bool check = event.value("error", "") == "browser";
            say(!check ? words::problem(event).title : hasChromium() ? "web/check_chromium"_i18n : "web/check_failed"_i18n);
            if (check)
                offerHere(false);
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
    // A login there must count for the extension.
    bool keep;
    std::function<void()> done;
    std::string url;
    uint64_t running = 0;
    Switcher* place  = nullptr;
    QrView* code     = nullptr;
    brls::Label *scan = nullptr, *address = nullptr, *note = nullptr;
    brls::Button *here = nullptr, *chromium = nullptr;
};

} // namespace

namespace web
{

bool asked(const std::string& error)
{
    return error == "login" || error == "browser";
}

bool helps(const std::string& error)
{
    return asked(error) || error == "source" || error == "empty" || error == "http" || error == "not_a_picture";
}

void open(const Json& what, bool keep, std::function<void()> done)
{
    Screen::open(new WebPageScreen(what, keep, std::move(done)));
}

void takeLogin()
{
    // Lives as long as the app: the answer may come after the first screen has gone.
    static core::Requests requests;
    requests.send({ { "request", "chromium_login" } }, [](const Json& event) {
        if (event.value("cookies", 0) > 0)
            popups::message("web/login_taken"_i18n);
    });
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
