#include "downloads.hpp"

#include "../images.hpp"
#include "../settings.hpp"
#include "manga.hpp"

using namespace brls::literals;

DownloadsScreen::DownloadsScreen()
    : Screen("downloads/title"_i18n)
    , news("downloads", [this](const Json& event) { progress(event); })
{
}

popups::Choice DownloadsScreen::entry()
{
    return { "downloads/title"_i18n, [] { Screen::open(new DownloadsScreen()); } };
}

brls::View* DownloadsScreen::content()
{
    auto* box = new brls::Box(brls::Axis::COLUMN);
    state     = new brls::Label();
    state->setFontSize(20);
    state->setMargins(16, 44, 8, 44);
    // An empty label takes half of the screen.
    state->setVisibility(brls::Visibility::GONE);
    box->addView(state);
    list           = new List(List::RowsWithCovers);
    list->onSelect = [this](size_t index) { select(index); };
    place          = new Switcher(list);
    box->addView(place);
    return box;
}

void DownloadsScreen::onContentAvailable()
{
    button("downloads/pause"_i18n, brls::BUTTON_X, [this] {
        // Stuck: X is another try.
        const bool stuck = now.is_object() && now.contains("stuck");
        const bool pause = !stuck && !settings::get("downloads_paused", false).get<bool>();
        settings::set("downloads_paused", pause);
        load();
    });
    button("library/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    load();
}

void DownloadsScreen::ask(Json request)
{
    requests.send(request, complain);
}

void DownloadsScreen::load()
{
    requests.send({ { "request", "downloads" } }, [this](const Json& event) { show(event); });
}

static std::string pages(const Json& now)
{
    return now["count"].is_number() ? brls::getStr("reader/page_of", now["done"].get<int>(), now["count"].get<int>()) : "downloads/starting"_i18n;
}

void DownloadsScreen::show(const Json& event)
{
    if (failed(event))
        return place->status()->error("downloads", event, [this] { load(); });
    std::vector<Item> items;
    rows.clear();
    const auto heading = [&](const std::string& text) {
        Item item { text };
        item.heading = true;
        items.push_back(item);
        rows.emplace_back();
    };
    if (!event["queue"].empty())
        heading("downloads/queue"_i18n);
    for (const Json& one : event["queue"])
    {
        Item item { one["title"] };
        item.subtitle = one["name"];
        item.picture  = images::cover(one["manga"]);
        if (one["state"] == "failed")
        {
            const Json why = Json::parse(one["error"].get<std::string>(), nullptr, false);
            item.detail    = "downloads/failed"_i18n;
            if (why.is_object())
                item.subtitle = brls::getStr("manga/chapter_facts", item.subtitle, words::problem(why).title);
        }
        items.push_back(item);
        rows.push_back(one);
    }
    if (!event["there"].empty())
        heading("downloads/there"_i18n);
    for (const Json& one : event["there"])
    {
        Item item { one["title"] };
        item.subtitle = words::amount("manga/chapters", one["chapters"]);
        item.detail   = words::size(one["bytes"]);
        item.picture  = images::cover(one["manga"]);
        items.push_back(item);
        rows.push_back(one);
    }
    const Json& unknown = event["unknown"];
    if (unknown["chapters"] != 0)
    {
        heading("downloads/unknown"_i18n);
        Item item { words::amount("manga/chapters", unknown["chapters"]) };
        item.subtitle = "downloads/unknown_hint"_i18n;
        item.detail   = words::size(unknown["bytes"]);
        items.push_back(item);
        rows.push_back({ { "unknown", true } });
    }
    room = brls::getStr("downloads/room", words::size(event["bytes"]), words::size(event["limit"]));
    const int64_t next = event["queue"].empty() ? 0 : event["queue"][0]["manga"].get<int64_t>();
    const int64_t before = std::exchange(first, next);
    core::log(fmt::format("screen downloads: {} wait, {} manga there, {} unknown{}", event["queue"].size(), event["there"].size(), unknown["chapters"].get<int64_t>(),
        before != 0 && next != 0 && before != next ? ", another one first" : ""));
    if (rows.empty())
    {
        list->set({});
        now = event["now"];
        state->setVisibility(brls::Visibility::GONE);
        return place->status()->message("downloads/empty"_i18n, "downloads/empty_hint"_i18n);
    }
    list->change(std::move(items));
    place->showContent();
    now = event["now"];
    progress(now);
}

void DownloadsScreen::progress(const Json& event)
{
    const bool other = now.is_object() && now["changes"] != event["changes"];
    now              = event;
    if (other)
        return load();
    std::string text;
    if (event["paused"].get<bool>())
        text = "downloads/paused"_i18n;
    else if (event.contains("stuck"))
        text = words::problem(event["stuck"]).title;
    else if (event["waiting"] != 0)
        text = words::amount("downloads/waiting", event["waiting"]);
    state->setText(text.empty() ? room : brls::getStr("manga/chapter_facts", text, room));
    state->setVisibility(room.empty() || rows.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    hint(brls::BUTTON_X, event["paused"].get<bool>() || event.contains("stuck") ? "downloads/go_on"_i18n : "downloads/pause"_i18n);
    for (size_t i = 0; event.contains("chapter") && i < rows.size(); i++)
        if (rows[i].is_object() && rows[i].contains("chapter") && rows[i]["chapter"] == event["chapter"])
        {
            Item item { rows[i]["title"] };
            item.subtitle = rows[i]["name"];
            item.picture  = images::cover(rows[i]["manga"]);
            item.detail   = pages(event);
            list->change(i, std::move(item));
        }
}

void DownloadsScreen::select(size_t index)
{
    const Json row = rows[index];
    if (!row.is_object())
        return;
    if (row.contains("unknown"))
        return popups::ask("downloads/unknown_question"_i18n, "hints/delete"_i18n,
            [this] { ask({ { "request", "remove_downloads" }, { "unknown", true } }); });
    const int64_t manga = row["manga"];
    if (row.contains("chapters"))
        return popups::menu(row["title"],
            { { "downloads/open"_i18n, [manga] { Screen::open(new MangaScreen(manga)); } },
                { "downloads/remove_read"_i18n, [this, manga] { ask({ { "request", "remove_downloads" }, { "manga", manga }, { "read", true } }); } },
                { "downloads/remove_all"_i18n, [this, manga] {
                     popups::ask("downloads/remove_question"_i18n, "hints/delete"_i18n,
                         [this, manga] { ask({ { "request", "remove_downloads" }, { "manga", manga } }); });
                 } } });
    const int64_t chapter = row["chapter"];
    const auto move = [this](Json what, const char* to) {
        what["request"] = "move_downloads";
        what["to"]      = to;
        ask(what);
    };
    const Json one = { { "chapters", { chapter } } }, all = { { "manga", manga } };
    popups::menu(row["name"],
        { { row["state"] == "failed" ? "status/retry"_i18n : "downloads/first"_i18n, [=] { move(one, "first"); } },
            { "downloads/last"_i18n, [=] { move(one, "last"); } },
            { "downloads/manga_first"_i18n, [=] { move(all, "first"); } },
            { "downloads/manga_last"_i18n, [=] { move(all, "last"); } },
            { "downloads/cancel"_i18n, [this, chapter] { ask({ { "request", "cancel_downloads" }, { "chapters", { chapter } } }); } },
            { "downloads/open"_i18n, [manga] { Screen::open(new MangaScreen(manga)); } } });
}

void DownloadsScreen::sort()
{
    const auto by = [this](const char* what, bool down) {
        return [this, what, down] { ask({ { "request", "sort_downloads" }, { "by", what }, { "down", down } }); };
    };
    popups::menu("downloads/sort"_i18n,
        { { "downloads/sort_number"_i18n, by("number", false) }, { "downloads/sort_number_down"_i18n, by("number", true) },
            { "downloads/sort_uploaded"_i18n, by("uploaded", false) }, { "downloads/sort_uploaded_down"_i18n, by("uploaded", true) } });
}

void DownloadsScreen::menu()
{
    popups::menu("library/more"_i18n,
        { { "downloads/sort"_i18n, [this] { sort(); } },
            { "downloads/retry"_i18n, [this] { ask({ { "request", "retry_downloads" } }); } },
            { "downloads/cancel_all"_i18n, [this] { ask({ { "request", "cancel_downloads" } }); } },
            { "downloads/remove_read"_i18n, [this] {
                 popups::ask("downloads/remove_read_question"_i18n, "hints/delete"_i18n,
                     [this] { ask({ { "request", "remove_downloads" }, { "read", true } }); });
             } } });
}
