#include "diagnostics.hpp"

#include <algorithm>
#include <ctime>

#include "../ui/qr.hpp"
#include "main_screen.hpp"
#include "screen.hpp"

using namespace brls::literals;

// As many lines as fit under each other at 720p.
static constexpr size_t LINES = 20;
static constexpr size_t WIDTH = 130;

// The first `count` characters, not cut inside one.
static std::string shorten(const std::string& text, size_t count)
{
    size_t end = 0;
    for (size_t i = 0; i < text.size(); i++)
    {
        const bool starts = (static_cast<unsigned char>(text[i]) & 0xC0) != 0x80;
        if (starts && count-- == 0)
            return text.substr(0, end);
        end = i + 1;
    }
    return text;
}

// The report for a phone's camera, in as many codes as it needs.
class CodesScreen : public Screen
{
  public:
    explicit CodesScreen(std::vector<std::vector<std::string>> codes)
        : Screen("diagnostics/codes"_i18n)
        , codes(std::move(codes))
    {
    }

  private:
    brls::View* content() override
    {
        auto* box = new brls::Box(brls::Axis::ROW);
        box->setGrow(1);
        box->setAlignItems(brls::AlignItems::CENTER);
        box->setJustifyContent(brls::JustifyContent::CENTER);
        box->setFocusable(true);
        box->setHideHighlight(true);
        box->addView(code = new QrView(560));
        text = new brls::Label();
        text->setFontSize(22);
        text->setWidth(420);
        text->setMarginLeft(48);
        box->addView(text);
        show(0);
        return box;
    }

    void onContentAvailable() override
    {
        if (codes.size() > 1)
            button("diagnostics/next_code"_i18n, brls::BUTTON_A, [this] { show((at + 1) % codes.size()); });
    }

    void show(size_t which)
    {
        at = which;
        code->show(codes[at]);
        text->setText(brls::getStr("diagnostics/code_note", at + 1, codes.size()));
        core::log(fmt::format("screen codes: {} of {}", at + 1, codes.size()));
    }

    std::vector<std::vector<std::string>> codes;
    size_t at         = 0;
    QrView* code      = nullptr;
    brls::Label* text = nullptr;
};

DiagnosticsScreen::DiagnosticsScreen(const std::string& autorun)
    : autorun(autorun)
{
}

DiagnosticsScreen::~DiagnosticsScreen()
{
    *alive = false;
    MainScreen::stayAwake("benchmarks", false);
}

void DiagnosticsScreen::onContentAvailable()
{
    for (size_t i = 0; i < LINES; i++)
    {
        auto* line = new brls::Label();
        line->setFontSize(16);
        line->setSingleLine(true);
        line->setHeight(22);
        line->setShrink(0);
        lines->addView(line);
    }
    if (autorun == "writes")
    {
        // Until the emulator is stopped (tools/run-emulator.sh).
        run("writes");
        return;
    }
    const auto quit = [] {
        core::log("autorun finished");
        brls::Application::quit();
    };
    if (autorun == "network")
    {
        run("live", quit);
        return;
    }
    if (!autorun.empty())
    {
        run("offline", [this, quit] {
            run("endurance", [this, quit] {
                measure(quit);
            });
        });
        return;
    }
    const auto button = [this](const std::string& label, brls::ControllerButton which, std::function<void()> then) {
        this->registerAction(label, which, [then](brls::View*) {
            then();
            return true;
        });
    };
    button("diagnostics/measure"_i18n, brls::BUTTON_A, [this] { measure(); });
    button("diagnostics/live"_i18n, brls::BUTTON_LB, [this] { run("live"); });
    button("diagnostics/offline"_i18n, brls::BUTTON_X, [this] { run("offline"); });
    button("diagnostics/endurance"_i18n, brls::BUTTON_Y, [this] { run("endurance"); });
    button("diagnostics/writes"_i18n, brls::BUTTON_RB, [this] { run("writes"); });
    button("diagnostics/codes"_i18n, brls::BUTTON_BACK, [this] {
        if (!running && !codes.empty())
            Screen::open(new CodesScreen(codes));
    });
    button("diagnostics/page"_i18n, brls::BUTTON_RT, [this] {
        if (!running && !all.empty())
            show((page + 1) % ((all.size() + LINES - 1) / LINES));
    });
    offer();
    core::log("screen diagnostics");
}

// While a test runs, the newest lines. Afterwards, one page after the other.
void DiagnosticsScreen::show(size_t which)
{
    page                = which;
    const size_t from   = running ? all.size() - std::min(all.size(), LINES) : page * LINES;
    for (size_t i = 0; i < LINES; i++)
        static_cast<brls::Label*>(lines->getChildren()[i])->setText(from + i < all.size() ? shorten(all[from + i], WIDTH) : "");
    if (!running && !file.empty())
        status->setText(brls::getStr("diagnostics/kept", page + 1, (all.size() + LINES - 1) / LINES, file));
}

void DiagnosticsScreen::add(const std::string& line)
{
    all.push_back(line);
    show(0);
}

void DiagnosticsScreen::start()
{
    all.clear();
    codes.clear();
    file.clear();
    running = good = true;
    show(0);
    offer();
    status->setText("diagnostics/running"_i18n);
    MainScreen::stayAwake("benchmarks", true);
}

void DiagnosticsScreen::end(bool good)
{
    running = false;
    MainScreen::stayAwake("benchmarks", false);
    status->setText(good ? "diagnostics/passed"_i18n : "diagnostics/failed"_i18n);
    offer();
}

// The buttons for a report, only while there is one.
void DiagnosticsScreen::offer()
{
    if (!autorun.empty())
        return;
    getContentView()->setActionAvailable(brls::BUTTON_BACK, !running && !codes.empty());
    getContentView()->setActionAvailable(brls::BUTTON_RT, !running && all.size() > LINES);
    brls::Application::getGlobalHintsUpdateEvent()->fire();
}

void DiagnosticsScreen::run(const std::string& test, std::function<void()> then)
{
    if (running)
        return;
    start();
    const bool sent = 0 != requests.send({ { "request", "diagnostics" }, { "test", test }, { "every", !autorun.empty() } }, [this, then](const core::Json& event) {
        if (event.value("event", "") == "line")
        {
            add(event.value("text", ""));
            return;
        }
        end(event.value("ok", false));
        if (then)
            then();
    });
    if (!sent)
        end(false);
}

void DiagnosticsScreen::measure(std::function<void()> then)
{
    if (running)
        return;
    start();
    for (const std::string& line : benchmark::console())
    {
        core::log(line);
        add(line);
    }
    const core::Json request { { "request", "diagnostics" }, { "test", "measure" }, { "files", std::string(BRLS_ASSET("benchmark")) }, { "every", !autorun.empty() } };
    const bool sent = 0 != requests.send(request, [this, then](const core::Json& event) {
        if (event.value("event", "") == "line")
        {
            add(event.value("text", ""));
            return;
        }
        good     = event.value("ok", false);
        decoding = std::make_unique<benchmark::Decoding>([this](const std::string& line) {
            core::log(line);
            good = good && line.rfind("FAILED", 0) != 0;
            add(line);
        }, [this, then] {
            // Not from inside of it.
            brls::sync([this, then, alive = alive] {
                if (!*alive)
                    return;
                decoding.reset();
                draw(then);
            });
        });
    });
    if (!sent)
        end(false);
}

void DiagnosticsScreen::draw(std::function<void()> then)
{
    const auto line = [this](const std::string& line) {
        core::log(line);
        good = good && line.rfind("FAILED", 0) != 0;
        add(line);
    };
    brls::Application::pushActivity(new benchmark::Drawing(line, [this, then] { report(then); }, [this] { report(nullptr); }), brls::TransitionAnimation::NONE);
}

void DiagnosticsScreen::report(std::function<void()> then)
{
    const std::time_t now = std::time(nullptr);
    char name[32]         = "";
    std::strftime(name, sizeof name, "%Y-%m-%d-%H%M", std::localtime(&now));
    const bool sent = 0 != requests.send({ { "request", "report" }, { "name", name }, { "lines", all } }, [this, then](const core::Json& event) {
        end(good);
        if (event.value("event", "") == "report")
        {
            codes = event["codes"].get<std::vector<std::vector<std::string>>>();
            file  = event.value("file", "");
            show(0);
            offer();
        }
        core::log("benchmarks finished: " + (file.empty() ? "no report" : file));
        if (then)
            then();
    });
    if (!sent)
        end(false);
}
