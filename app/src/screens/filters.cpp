#include "filters.hpp"

using namespace brls::literals;

FilterScreen::FilterScreen(const Json& filters, std::function<void(const Json&)> done)
    : Screen("source/filter"_i18n)
    , filters(filters)
    , done(std::move(done))
{
}

brls::View* FilterScreen::content()
{
    brls::Box* box;
    brls::View* scroll = column(box);
    for (size_t i = 0; i < filters.size(); i++)
        add(box, Json::json_pointer() / i);
    return scroll;
}

void FilterScreen::onContentAvailable()
{
    button("filters/apply"_i18n, brls::BUTTON_X, [this] {
        brls::Application::popActivity(brls::TransitionAnimation::FADE, [done = done, filters = filters] { done(filters); });
    });
    button("hints/cancel"_i18n, brls::BUTTON_B, [] { brls::Application::popActivity(); });
    core::log("screen filters: " + std::to_string(filters.size()));
}

// The kinds are Mihon's.
void FilterScreen::add(brls::Box* box, const Json::json_pointer& at)
{
    const Json& filter     = filters[at];
    const std::string kind = filter.value("kind", ""), name = filter.value("name", "");
    const Json state       = filter.value("state", Json());
    const auto set         = [this, at](const Json& value) { filters[at]["state"] = value; };
    std::vector<std::string> options;
    for (const Json& option : filter.value("options", Json::array()))
        options.push_back(option.is_string() ? option.get<std::string>() : option.dump());

    if (kind == "header")
    {
        auto* label = new brls::Label();
        label->setText(name);
        label->setMargins(12, 16, 12, 16);
        box->addView(label);
    }
    else if (kind == "group")
    {
        box->addView(heading(name));
        const size_t children = filter.value("children", Json::array()).size();
        for (size_t i = 0; i < children; i++)
            add(box, at / "children" / i);
    }
    else if (kind == "text")
    {
        auto* input = new brls::InputCell();
        input->init(name, state.is_string() ? state.get<std::string>() : "", [set](const std::string& text) { set(text); }, "", name, 250);
        box->addView(input);
    }
    else if (kind == "checkbox")
    {
        auto* cell = new brls::BooleanCell();
        cell->init(name, state == true, [set](bool on) { set(on); });
        box->addView(cell);
    }
    else if (kind == "select" && !options.empty())
    {
        auto* cell = new brls::SelectorCell();
        cell->init(name, options, state.is_number() ? state.get<int>() : 0, [](int) {}, [set](int which) {
            if (which >= 0)
                set(which);
        });
        box->addView(cell);
    }
    else if (kind == "tristate")
    {
        auto* cell = new brls::SelectorCell();
        cell->init(name, { "filters/any"_i18n, "filters/with"_i18n, "filters/without"_i18n }, state.is_number() ? state.get<int>() : 0,
            [](int) {}, [set](int which) {
                if (which >= 0)
                    set(which);
            });
        box->addView(cell);
    }
    else if (kind == "sort" && !options.empty())
    {
        auto* by     = new brls::SelectorCell();
        auto* up     = new brls::BooleanCell();
        int selected = state.is_object() ? state.value("index", 0) : 0;
        bool rising  = state.is_object() && state.value("ascending", false);
        by->init(name, options, selected, [](int) {}, [this, at, up](int which) {
            if (which >= 0)
                filters[at]["state"] = { { "index", which }, { "ascending", up->isOn() } };
        });
        up->init("filters/rising"_i18n, rising, [this, at, by](bool on) {
            filters[at]["state"] = { { "index", by->getSelection() }, { "ascending", on } };
        });
        box->addView(by);
        box->addView(up);
    }
}
