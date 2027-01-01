#include "views.hpp"

#include "../core.hpp"
#include "../settings.hpp"
#include "popups.hpp"

using namespace brls::literals;

namespace views
{

struct View
{
    const char* name; // in the settings, and of its label
    List::Shape shape;
};

static constexpr View VIEWS[] = { { "compact", List::CompactGrid }, { "comfortable", List::ComfortableGrid }, { "list", List::MangaRows } };

static const View& find(const char* setting)
{
    const std::string name = settings::get(setting, "comfortable");
    for (const View& view : VIEWS)
        if (view.name == name)
            return view;
    return VIEWS[1];
}

List::Shape saved(const char* setting)
{
    return find(setting).shape;
}

std::string name(const char* setting)
{
    return find(setting).name;
}

void choose(const char* setting, List* list, std::optional<popups::Choice> also)
{
    std::vector<popups::Choice> choices;
    int selected          = 0;
    const List::Shape now = saved(setting);
    for (const View& view : VIEWS)
    {
        if (view.shape == now)
            selected = static_cast<int>(choices.size());
        choices.push_back({ brls::getStr("views/" + std::string(view.name)), [setting, list, view] {
                               settings::set(setting, view.name);
                               list->reshape(view.shape);
                               core::log(std::string(setting) + ": " + view.name);
                           } });
    }
    if (also)
        choices.push_back(*also);
    popups::menu("views/title"_i18n, choices, selected);
}

} // namespace views
