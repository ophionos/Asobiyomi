#include "settings_tab.hpp"

#include <fstream>
#include <iterator>

#include "../settings.hpp"
#include "diagnostics.hpp"
#include "source.hpp"
#include "stores.hpp"

using namespace brls::literals;

// A long text from a file, such as the licences.
class TextScreen : public Screen
{
  public:
    TextScreen(const std::string& title, const std::string& file)
        : Screen(title)
        , file(file)
    {
    }
    brls::View* content() override
    {
        brls::Box* box;
        brls::ScrollingFrame* scroll = column(box);
        std::ifstream in(file);
        const std::string all { std::istreambuf_iterator<char>(in), {} };
        // One label for each part, so that the focus can walk down.
        for (size_t from = 0; from < all.size();)
        {
            const size_t end = std::min(all.find("\n\n", from), all.size());
            auto* label      = new brls::Label();
            label->setText(all.substr(from, end - from));
            label->setFontSize(18);
            label->setMarginBottom(16);
            label->setFocusable(true);
            box->addView(label);
            from = end + 2;
        }
        return scroll;
    }

  private:
    std::string file;
};

// A setting with several values, stored as the number of the one chosen.
static brls::View* choice(const std::string& key, const std::vector<std::string>& values, int otherwise)
{
    std::vector<std::string> labels;
    for (const std::string& value : values)
        labels.push_back(brls::getStr("settings/" + key + "/" + value));
    auto* cell = new brls::SelectorCell();
    cell->init(brls::getStr("settings/" + key + "/title"), labels, std::clamp(settings::get(key, otherwise).get<int>(), 0, static_cast<int>(values.size()) - 1),
        [key](int which) { settings::set(key, which); });
    cell->setMinHeight(72);
    return cell;
}

static brls::View* toggle(const std::string& key, bool otherwise)
{
    auto* cell = new brls::BooleanCell();
    cell->init(brls::getStr("settings/" + key), settings::get(key, otherwise), [key](bool on) { settings::set(key, on); });
    cell->setMinHeight(72);
    return cell;
}

SettingsTab::SettingsTab()
{
    addView(column(box));

    box->addView(heading("settings/sources"_i18n));
    box->addView(cell("stores/title"_i18n, "", [] { Screen::open(new StoresScreen()); }));
    box->addView(cell("browse/languages"_i18n, "", [] { chooseLanguages([] {}); }));
    box->addView(toggle("adult", true));

    box->addView(heading("settings/reader"_i18n));
    box->addView(choice("reader_direction", { "left_to_right", "right_to_left", "vertical" }, 1));
    box->addView(choice("reader_fit", { "screen", "width", "height", "original" }, 0));
    box->addView(choice("reader_split", { "portrait", "always", "never" }, 0));
    box->addView(choice("reader_zoom_on_turn", { "reset", "keep" }, 0));
    box->addView(choice("reader_background", { "black", "gray", "white" }, 0));
    box->addView(toggle("reader_page_number", true));
    box->addView(toggle("reader_auto_strip", true));
    box->addView(choice("reader_strip_width", { "half", "three_quarters", "full" }, 0));

    box->addView(heading("settings/storage"_i18n));
    box->addView(used = cell("settings/cache"_i18n, "", [this] {
        popups::ask("settings/clear_question"_i18n, "settings/clear"_i18n, [this] {
            requests.send({ { "request", "clear_cache" } }, [this](const Json& event) {
                complain(event);
                space();
            });
        });
    }));

    box->addView(heading("settings/about"_i18n));
    requests.send({ { "request", "ping" } }, [this](const Json& event) {
        box->addView(cell("settings/version"_i18n, event.value("version", ""), [] {
            // Hidden: nothing says so (docs/TESTING.md).
            brls::Application::pushActivity(new DiagnosticsScreen());
        }));
        box->addView(cell("settings/licences"_i18n, "", [] { Screen::open(new TextScreen("settings/licences"_i18n, BRLS_ASSET("licences.txt"))); }));
        auto* note = new brls::Label();
        note->setText("settings/note"_i18n);
        note->setFontSize(18);
        note->setTextColor(brls::Application::getTheme()["asobi/faint"]);
        note->setMargins(16, 16, 0, 16);
        box->addView(note);
    });
    space();
    core::log("screen settings");
}

void SettingsTab::space()
{
    requests.send({ { "request", "space" } }, [this](const Json& event) {
        if (!failed(event))
            used->setDetailText(words::size(event["covers"].get<uint64_t>() + event["pages"].get<uint64_t>()));
    });
}
