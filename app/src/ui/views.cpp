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

static constexpr View VIEWS[] = { { "compact", List::CompactGrid }, { "comfortable", List::ComfortableGrid }, { "covers", List::CoversGrid },
    { "list", List::MangaRows } };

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

void choose(const char* setting, List* list, const std::vector<popups::Choice>& also)
{
    std::vector<popups::Choice> choices;
    int selected          = 0;
    const List::Shape now = saved(setting);
    for (const View& view : VIEWS)
    {
        // As in Mihon: in a source, a cover may be all that isn't known yet.
        if (view.shape == List::CoversGrid && std::string(setting) != LIBRARY)
            continue;
        if (view.shape == now)
            selected = static_cast<int>(choices.size());
        choices.push_back({ brls::getStr("views/" + std::string(view.name)), [setting, list, view] {
                               settings::set(setting, view.name);
                               list->reshape(view.shape);
                               core::log(std::string(setting) + ": " + view.name);
                           } });
    }
    choices.insert(choices.end(), also.begin(), also.end());
    popups::menu("views/title"_i18n, choices, selected);
}

static constexpr const char* COLUMNS = "library_columns";
// With fewer, a cover doesn't fit on the screen. With more, no word of a title fits below one.
static constexpr int FEWEST = 3, MOST = 8;

int columns()
{
    const int saved = settings::get(COLUMNS, 0);
    return saved >= FEWEST && saved <= MOST ? saved : 0;
}

void chooseColumns(List* list)
{
    std::vector<std::string> names { "views/columns_automatic"_i18n };
    for (int i = FEWEST; i <= MOST; i++)
        names.push_back(std::to_string(i));
    const int now = columns();
    popups::choose("views/columns"_i18n, names, now == 0 ? 0 : now - FEWEST + 1, [list](int which) {
        settings::set(COLUMNS, which == 0 ? 0 : which - 1 + FEWEST);
        list->setColumns(columns());
        core::log("library_columns: " + std::to_string(columns()));
    });
}

} // namespace views
