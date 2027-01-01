#include "matches.hpp"

#include <algorithm>

#include "../images.hpp"
#include "../incognito.hpp"
#include "../settings.hpp"
#include "browse.hpp"
#include "downloads.hpp"
#include "main_screen.hpp"
#include "manga.hpp"

using namespace brls::literals;

// The sources that were chosen the last time.
static constexpr const char* CHOSEN = "match_sources";

void findMatches(core::Requests& requests, std::vector<Leaving> manga, const Json& from)
{
    askForSources(requests, [manga = std::move(manga), from](Json sources) {
        // Files on the card are no place to move to.
        sources.erase(std::remove_if(sources.begin(), sources.end(), [&](const Json& s) { return s["id"] == from.value("id", Json()) || s.value("local", false); }), sources.end());
        if (sources.empty())
            return popups::message("moving/no_other_source"_i18n);
        const auto open = [manga](const Json& chosen) { Screen::open(new MatchesScreen(manga, chosen)); };
        if (sources.size() == 1)
            return open(sources);
        const Json before = settings::get(CHOSEN, Json::array());
        const auto was    = [&](const Json& s) { return std::find(before.begin(), before.end(), s["id"]) != before.end(); };
        const bool known  = std::any_of(sources.begin(), sources.end(), was), pinned = std::any_of(sources.begin(), sources.end(), isPinned);
        std::vector<std::string> names;
        std::vector<popups::Part> parts;
        for (const Json& source : sources)
        {
            names.push_back(words::source(source["name"], source["language"]));
            // If a site is gone, it is gone in all languages.
            const bool same = source["name"] == from.value("name", Json());
            parts.push_back(!same && (known ? was(source) : !pinned || isPinned(source)) ? popups::Part::All : popups::Part::None);
        }
        popups::chooseParts("moving/where"_i18n, names, parts, "moving/search"_i18n, [sources, open](const std::vector<popups::Part>& parts) {
            Json chosen = Json::array(), ids = Json::array();
            for (size_t i = 0; i < parts.size(); i++)
                if (parts[i] == popups::Part::All)
                {
                    chosen.push_back(sources[i]);
                    ids.push_back(sources[i]["id"]);
                }
            if (chosen.empty())
                return popups::message("moving/choose_where"_i18n);
            settings::set(CHOSEN, ids);
            open(chosen);
        });
    });
}

MatchesScreen::MatchesScreen(const std::vector<Leaving>& manga, const Json& sources)
    : Screen("")
    , sources(sources)
{
    for (const Leaving& one : manga)
        rows.push_back({ one });
}

MatchesScreen::~MatchesScreen()
{
    MainScreen::stayAwake("matches", false);
}

brls::View* MatchesScreen::content()
{
    list           = new List(List::RowsWithCovers);
    list->onSelect = [this](size_t index) { press(index); };
    return place = new Switcher(list);
}

void MatchesScreen::onContentAvailable()
{
    button("moving/move"_i18n, brls::BUTTON_X, [this] { ask(); });
    button("moving/by_hand"_i18n, brls::BUTTON_Y, [this] {
        if (Row* row = current())
            searchByHand(*row);
    });
    button("browse/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    find();
}

void MatchesScreen::find()
{
    Json manga = Json::array(), where = Json::array();
    for (const Row& row : rows)
        if (!row.ended)
            manga.push_back(row.manga.id);
    for (const Json& source : sources)
        where.push_back(source["id"]);
    rebuild();
    MainScreen::stayAwake("matches", true);
    requests.send({ { "request", "find_matches" }, { "manga", manga }, { "sources", where } }, [this](const Json& event) {
        if (event["event"] == "progress")
            return take(event);
        MainScreen::stayAwake("matches", false);
        if (failed(event))
            return place->status()->error("matches", event, [this] { find(); });
        const auto found = std::count_if(rows.begin(), rows.end(), [](const Row& row) { return row.match.is_object(); });
        core::log(fmt::format("screen matches: {} of {}", found, rows.size()));
    });
}

void MatchesScreen::take(const Json& event)
{
    for (size_t i = 0; i < rows.size(); i++)
    {
        Row& row = rows[i];
        if (row.manga.id != event["manga"])
            continue;
        row.match  = event["match"];
        row.failed = event["failed"];
        row.ended  = true;
        row.chosen = row.match.is_object() && row.match["unsure"].is_null();
        list->change(i, item(row));
    }
    sayTitle();
}

static std::string chapters(const Json& side)
{
    const std::string count = words::amount("manga/chapters", side["chapters"]);
    return side["last"].is_number() ? brls::getStr("moving/up_to", count, fmt::format("{:g}", side["last"].get<double>())) : count;
}

Item MatchesScreen::item(const Row& row) const
{
    Item item { row.manga.title };
    item.picture = images::cover(row.manga.id);
    item.chosen  = row.chosen;
    if (!row.ended)
    {
        item.detail = "browse/searching"_i18n;
        return item;
    }
    if (!row.match.is_object())
    {
        item.detail   = "moving/no_match"_i18n;
        item.subtitle = row.failed ? words::amount("moving/no_answer", row.failed) : "";
        return item;
    }
    // The new one's, so that a wrong one is noticed.
    item.picture             = images::cover(row.match["id"]);
    const Json &from         = row.match["from"], &to = row.match["to"];
    const std::string source = words::source(to["source_name"], to["language"]);
    item.subtitle            = brls::getStr("moving/old_and_new", chapters(from), source, chapters(to));
    if (row.stayed)
        item.detail = "moving/stayed_here"_i18n;
    else if (row.match["unsure"].is_string())
    {
        const std::string why = row.match["unsure"];
        item.detail           = brls::getStr("moving/unsure_" + why);
        if (why == "title")
            item.subtitle = brls::getStr("moving/called", to["title"].get<std::string>(), source, chapters(to));
    }
    else if (row.match["lost"] != 0)
        item.detail = words::amount("moving/lost_short", row.match["lost"]);
    return item;
}

void MatchesScreen::rebuild()
{
    sayTitle();
    if (rows.empty())
        return place->status()->message("moving/all_done"_i18n, "");
    std::vector<Item> items;
    for (const Row& row : rows)
        items.push_back(item(row));
    list->set(std::move(items), true);
    place->showContent();
}

void MatchesScreen::sayTitle()
{
    const auto count = [this](bool Row::*what) { return std::count_if(rows.begin(), rows.end(), [what](const Row& row) { return row.*what; }); };
    const auto ended = count(&Row::ended);
    if (rows.empty())
        return frame->setTitle("moving/several"_i18n);
    frame->setTitle(ended < static_cast<long>(rows.size()) ? brls::getStr("moving/looking", ended, rows.size())
                                                         : words::amount("library/chosen", count(&Row::chosen)));
}

MatchesScreen::Row* MatchesScreen::current()
{
    const auto index = list->current();
    return index && *index < rows.size() && !moving ? &rows[*index] : nullptr;
}

void MatchesScreen::press(size_t index)
{
    Row& row = rows[index];
    if (moving || !row.ended)
        return;
    if (!row.match.is_object())
        return searchByHand(row);
    row.chosen = !row.chosen;
    list->change(index, item(row));
    sayTitle();
}

void MatchesScreen::chooseAll(bool on)
{
    for (Row& row : rows)
        row.chosen = on && row.match.is_object();
    rebuild();
}

// What is chosen there moves at once, after its own question.
void MatchesScreen::searchByHand(Row& row)
{
    const auto moved = [this, id = row.manga.id](int64_t) {
        rows.erase(std::remove_if(rows.begin(), rows.end(), [id](const Row& row) { return row.manga.id == id; }), rows.end());
        rebuild();
    };
    searchEverywhere(requests, row.manga.title, std::make_shared<moving::Plan>(moving::Plan { row.manga.id, this, moved }));
}

void MatchesScreen::menu()
{
    if (moving || rows.empty())
        return;
    std::vector<popups::Choice> choices = { DownloadsScreen::entry() };
    if (const Row* row = current())
    {
        if (row->match.is_object())
            choices.push_back({ "moving/open_new"_i18n, [id = row->match["id"].get<int64_t>()] { Screen::open(new MangaScreen(id)); } });
        choices.push_back({ "moving/open_old"_i18n, [id = row->manga.id] { Screen::open(new MangaScreen(id)); } });
    }
    choices.push_back({ "manga/choose_all"_i18n, [this] { chooseAll(true); } });
    choices.push_back({ "moving/choose_none"_i18n, [this] { chooseAll(false); } });
    popups::menu("browse/more"_i18n, choices);
}

void MatchesScreen::ask()
{
    if (moving)
        return;
    int64_t count = 0, read = 0, lost = 0, downloads = 0;
    for (const Row& row : rows)
    {
        if (!row.chosen)
            continue;
        count++;
        read += row.match["read"].get<int64_t>();
        lost += row.match["lost"].get<int64_t>();
        downloads += row.match["from"]["downloads"].get<int64_t>();
    }
    if (count == 0)
        return popups::message("library/choose_manga"_i18n);
    std::string question = words::amount("moving/question_all", count);
    if (read)
        question += "\n\n" + words::amount("moving/read", read);
    if (lost)
        question += "\n\n" + words::amount("moving/lost_all", lost);
    popups::ask(question,
        { { "moving/keep_both"_i18n, [this] { move(true, false); } },
            { "moving/move"_i18n, [this, downloads] {
                 if (downloads == 0)
                     return move(false, false);
                 popups::ask(words::amount("moving/downloads_question", downloads),
                     { { "manga/keep_downloads"_i18n, [this] { move(false, false); } }, { "manga/delete_downloads"_i18n, [this] { move(false, true); } } });
             } } });
}

void MatchesScreen::move(bool both, bool downloads)
{
    Json moves = Json::array();
    for (const Row& row : rows)
        if (row.chosen)
            moves.push_back({ row.manga.id, row.match["id"] });
    moving = true;
    frame->setTitle("moving/moving"_i18n);
    // All of them, even if this screen is closed meanwhile.
    const Json request = { { "request", "move_all" }, { "moves", moves }, { "both", both }, { "downloads", downloads } };
    core::lasting().send(request, [this, moves, both, there = std::weak_ptr<bool>(alive)](const Json& event) {
        complain(event);
        const auto stays = [&event](int64_t id) {
            return failed(event) || std::any_of(event["failed"].begin(), event["failed"].end(), [id](const Json& one) { return one["manga"] == id; });
        };
        if (!failed(event))
        {
            for (const Json& one : moves)
                images::coverChanged(one[1]);
            const size_t stayed = event["failed"].size();
            core::log(fmt::format("moved {} manga, {} stayed", moves.size() - stayed, stayed));
            if (stayed == 0)
                popups::message(words::amount(both ? "moving/added_all" : "moving/moved_all", static_cast<int64_t>(moves.size())));
            else
            {
                std::string names;
                for (size_t i = 0; i < std::min<size_t>(stayed, 5); i++)
                    names += "\n" + event["failed"][i]["title"].get<std::string>();
                popups::inform(words::amount("moving/stayed", static_cast<int64_t>(stayed)) + "\n" + names + (stayed > 5 ? "\n…" : ""));
            }
        }
        if (there.expired())
            return;
        moving = false;
        std::vector<Row> left;
        for (Row& row : rows)
        {
            row.stayed = row.chosen && stays(row.manga.id);
            if (!row.chosen || row.stayed)
                left.push_back(std::move(row));
        }
        rows = std::move(left);
        for (Row& row : rows)
            row.chosen = false;
        rebuild();
    });
}
