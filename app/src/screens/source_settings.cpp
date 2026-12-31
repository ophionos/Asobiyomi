#include "source_settings.hpp"

#include <algorithm>

using namespace brls::literals;

SourceSettingsScreen::SourceSettingsScreen(const Json& source)
    : Screen(brls::getStr("source_settings/title", source.value("name", "")))
    , source(source)
{
}

brls::View* SourceSettingsScreen::content()
{
    return place = new Switcher(column(box));
}

void SourceSettingsScreen::onContentAvailable()
{
    place->status()->loading();
    load();
}

void SourceSettingsScreen::load()
{
    requests.send({ { "request", "preferences" }, { "source", source["id"] } }, [this](const Json& event) {
        if (failed(event))
            return place->status()->error("source settings", event, [this] { load(); });
        core::log("screen source settings: " + std::to_string(event["preferences"].size()));
        if (event["preferences"].empty())
            return place->status()->message("source_settings/empty"_i18n, "");
        show(event["preferences"]);
        place->showContent();
    });
}

// The extension may refuse a value or change others with it, so the screen then shows what it says.
void SourceSettingsScreen::set(const std::string& key, const Json& value)
{
    // Saved even when the user leaves at once.
    const Json request = { { "request", "set_preference" }, { "source", source["id"] }, { "key", key }, { "value", value } };
    core::lasting().send(request, [this, alive = std::weak_ptr<bool>(alive)](const Json& event) {
        if (alive.expired())
            return complain(event);
        if (failed(event))
        {
            popups::inform(words::problem(event).title);
            return load();
        }
        core::log("source settings: saved");
        show(event["preferences"]);
    });
}

void SourceSettingsScreen::onResume()
{
    // Later: the focus comes back to its old row first.
    brls::sync([this, alive = std::weak_ptr<bool>(alive)] {
        if (!alive.expired() && !waiting.is_null())
            show(std::exchange(waiting, nullptr));
    });
}

void SourceSettingsScreen::show(const Json& preferences)
{
    if (!box->getChildren().empty() && !inFront())
    {
        waiting = preferences;
        return;
    }
    // Which row has the focus, to give it back.
    size_t focus             = 0;
    const auto& rows         = box->getChildren();
    const brls::View* before = brls::Application::getCurrentFocus();
    const auto found         = std::find_if(rows.begin(), rows.end(), [before](const brls::View* v) { return v == before; });
    const bool had           = found != rows.end();
    if (had)
        focus = found - rows.begin();
    const std::vector<brls::View*> old = rows;
    std::vector<brls::View*> added;
    for (const Json& p : preferences)
    {
        const std::string kind = p["kind"], key = p["key"], title = p["title"];
        std::string summary = p["summary"];
        const Json value       = p["value"];
        std::vector<std::string> entries, values;
        for (const Json& entry : p["entries"])
            entries.push_back(entry);
        for (const Json& one : p["values"])
            values.push_back(one);
        brls::View* view = nullptr;
        if (kind == "header")
            view = heading(title);
        else if (kind == "switch")
        {
            auto* row = new brls::BooleanCell();
            row->init(title, value == true, [this, key](bool on) { set(key, on); });
            row->setMinHeight(72);
            view = row;
        }
        else if (kind == "list")
        {
            const auto at      = std::find(values.begin(), values.end(), value.is_string() ? value.get<std::string>() : "");
            const int selected = at == values.end() ? -1 : static_cast<int>(at - values.begin());
            view = cell(title, selected < 0 ? "" : entries[selected], [this, title, key, entries, values, selected] {
                popups::choose(title, entries, std::max(0, selected), [this, key, values](int which) { set(key, values[which]); });
            });
        }
        else if (kind == "multi_list")
        {
            std::vector<bool> on;
            for (const std::string& one : values)
                on.push_back(std::find(value.begin(), value.end(), one) != value.end());
            const auto chosen = std::count(on.begin(), on.end(), true);
            view = cell(title, brls::getStr("source_settings/chosen", chosen, values.size()), [this, title, key, entries, values, on] {
                popups::chooseMany(title, entries, on, [this, key, values](const std::vector<bool>& on) {
                    Json chosen = Json::array();
                    for (size_t i = 0; i < on.size(); i++)
                        if (on[i])
                            chosen.push_back(values[i]);
                    set(key, chosen);
                });
            });
        }
        else if (kind == "text")
        {
            const std::string text = value.is_string() ? value.get<std::string>() : "";
            view                   = cell(title, text, [this, title, key, text] {
                popups::keyboard(title, text, [this, key](const std::string& typed) { set(key, typed); });
            });
        }
        else
            view = cell(title, "", nullptr);
        added.push_back(view);
        // Android puts the chosen value here, which the row shows already.
        if (summary == "%s")
            summary.clear();
        else if (const size_t at = summary.find("%s"); at != std::string::npos)
        {
            const auto chosen = std::find(values.begin(), values.end(), value.is_string() ? value.get<std::string>() : "");
            summary.replace(at, 2, chosen == values.end() ? "…" : entries[chosen - values.begin()]);
        }
        if (!summary.empty() && kind != "header")
        {
            auto* label = new brls::Label();
            label->setText(summary);
            label->setFontSize(18);
            label->setTextColor(brls::Application::getTheme()["asobi/faint"]);
            // The line belongs below both.
            auto* under = new brls::Box(brls::Axis::COLUMN);
            under->setPadding(0, 16, 14, 16);
            under->setLineColor(brls::Application::getTheme()["asobi/line"]);
            under->setLineBottom(1);
            under->addView(label);
            view->setLineBottom(0);
            added.push_back(under);
        }
    }
    // Above the old ones, where they stay, or the list would jump when those go.
    for (size_t i = 0; i < added.size(); i++)
        box->addView(added[i], i);
    // The focus moves before its old row goes.
    if (had && !added.empty())
        brls::Application::giveFocus(added[std::min(focus, added.size() - 1)]);
    for (brls::View* view : old)
        box->removeView(view);
}
