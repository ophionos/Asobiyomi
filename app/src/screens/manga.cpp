#include "manga.hpp"

#include "../images.hpp"
#include "../settings.hpp"
#include "ui/TextFit.hpp"
#include "reader.hpp"

using namespace brls::literals;

// Mihon's numbers for how chapters are shown (crates/asobi-core/src/reading.rs).
static constexpr int64_t ASCENDING = 0x1, ONLY_UNREAD = 0x2, ONLY_READ = 0x4, SORT_BY = 0x300, BY_NUMBER = 0x100, BY_DATE = 0x200;

static constexpr float LEFT = 430, TEXT = LEFT - 84, COVER = 144, BESIDE = TEXT - COVER - 16;

MangaScreen::MangaScreen(int64_t id)
    : Screen("")
    , id(id)
{
}

static brls::Label* text(float size, float top)
{
    auto* label = new brls::Label();
    label->setFontSize(size);
    label->setMarginTop(top);
    label->setWidth(TEXT);
    label->setLineHeight(1.35f);
    return label;
}

// The title bar has the whole title, as far as it fits there.
static std::string fitted(brls::Label* label, const std::string& text, int lines, float width = BESIDE)
{
    return snx::ui::fitLines(text, width, label->getFont(), label->getFontSize(), 1.35f, lines).text;
}

static brls::Button* wide(std::function<void()> run)
{
    auto* button = new brls::Button();
    button->setHeight(72);
    button->setWidth(TEXT);
    button->setMarginTop(14);
    button->setFontSize(20);
    button->registerClickAction([run](brls::View*) {
        run();
        return true;
    });
    return button;
}

brls::View* MangaScreen::content()
{
    const NVGcolor faint = brls::Application::getTheme()["asobi/faint"];
    auto* left           = new brls::Box(brls::Axis::COLUMN);
    left->setPadding(20, 16, 24, 60);
    // Beside the cover, so that a long title can't push the buttons off the screen.
    auto* above = new brls::Box(brls::Axis::ROW);
    cover       = new Picture(COVER, COVER * 1.5f);
    cover->setMarginRight(16);
    above->addView(cover);
    auto* beside = new brls::Box(brls::Axis::COLUMN);
    beside->addView(name = text(22, 0));
    beside->addView(people = text(18, 8));
    beside->addView(facts = text(18, 8));
    for (brls::Label* label : { name, people, facts })
        label->setWidth(BESIDE);
    above->addView(beside);
    left->addView(above);
    people->setTextColor(faint);
    facts->setTextColor(faint);
    left->addView(next = wide([this] { read(); }));
    // The chapter is in the button, below what it does.
    next->setAxis(brls::Axis::COLUMN);
    next->setHeight(84);
    next->addView(upcoming = text(17, 4));
    upcoming->setWidth(TEXT - 32);
    upcoming->setSingleLine(true);
    upcoming->setHorizontalAlign(brls::HorizontalAlign::CENTER);
    upcoming->setTextColor(brls::Application::getTheme()["brls/button/primary_enabled_text"]);
    left->addView(keep = wide([this] { favorite(); }));
    next->setStyle(&brls::BUTTONSTYLE_PRIMARY);
    left->addView(genres = text(18, 16));
    left->addView(about = text(18, 10));
    genres->setTextColor(faint);
    // Focus on the text scrolls to it.
    about->setFocusable(true);
    left->setDefaultFocusedIndex(1);

    auto* scroll = new brls::ScrollingFrame();
    scroll->setWidth(LEFT);
    scroll->setContentView(left);

    auto* right = new brls::Box(brls::Axis::COLUMN);
    right->setGrow(1);
    count = new brls::Label();
    count->setFontSize(20);
    count->setMargins(20, 24, 10, 44);
    count->setVisibility(brls::Visibility::GONE);
    right->addView(count);
    list = new List(List::Rows);
    list->onSelect = [this](size_t index) { openReader(manga["chapters"][index]["id"]); };
    place = new Switcher(list);
    right->addView(place);

    auto* row = new brls::Box(brls::Axis::ROW);
    row->addView(scroll);
    row->addView(right);
    return row;
}

void MangaScreen::onContentAvailable()
{
    button("manga/keep_short"_i18n, brls::BUTTON_X, [this] { favorite(); });
    button("manga/mark"_i18n, brls::BUTTON_Y, [this] { markMenu(); });
    button("manga/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    load(false);
}

void MangaScreen::onResume()
{
    load(false);
}

void MangaScreen::load(bool refresh)
{
    if (refresh)
        return ask();
    requests.send({ { "request", "manga" }, { "id", id }, { "parts", true } }, [this](const Json& event) {
        if (failed(event))
            return place->status()->error("manga", event, [this] { load(false); });
        if (!complete(event))
            return;
        show(event);
        // Not at each visit: it takes a while, and the first page would wait for it.
        if (!asked && event["old"])
            ask();
    });
}

void MangaScreen::ask()
{
    if (asking)
        return;
    asked = asking = true;
    if (!manga.is_object() || manga["chapters"].empty())
        place->status()->loading();
    requests.send({ { "request", "manga" }, { "id", id }, { "refresh", true }, { "parts", true } }, [this](const Json& event) {
        if (!failed(event) && !complete(event))
            return;
        asking = false;
        if (!failed(event))
            return show(event);
        // Without a network, what is stored is still there.
        if (manga.is_object() && !manga["chapters"].empty())
            return complain(event);
        place->status()->error("manga", event, [this] { ask(); });
    });
}

static std::string joined(const Json& list, const std::string& between)
{
    std::string all;
    for (const Json& one : list)
        all += (all.empty() ? "" : between) + one.get<std::string>();
    return all;
}

bool MangaScreen::complete(const Json& event)
{
    for (const Json& chapter : event["chapters"])
    {
        chapters.push_back(chapter);
        Item item { chapter["name"] };
        item.dim                  = chapter["read"];
        const std::string date    = words::date(chapter["date"]);
        const std::string group   = chapter["scanlators"];
        item.subtitle             = date.empty() || group.empty() ? date + group : brls::getStr("manga/chapter_facts", date, group);
        const int page            = chapter["page"];
        item.detail = item.dim ? "manga/read"_i18n : page > 0 ? brls::getStr("manga/at_page", page + 1) : "";
        items.push_back(std::move(item));
    }
    return event.value("event", "") != "part";
}

void MangaScreen::show(const Json& event)
{
    manga             = event;
    manga["chapters"] = std::exchange(chapters, Json::array());
    frame->setTitle(manga["title"]);
    name->setText(fitted(name, manga["title"], 5));
    cover->show(images::cover(id));
    const std::string author = manga["author"], artist = manga["artist"];
    const std::string both   = author == artist || artist.empty() ? author : author + ", " + artist;
    people->setText(fitted(people, both, 2));
    people->setVisibility(both.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    const std::string known  = words::find("manga/status/" + std::to_string(manga["status"].get<int>()));
    const std::string source = manga["source_name"];
    facts->setText(known.empty() ? source : brls::getStr("manga/facts", known, source));
    genres->setText(joined(manga["genres"], ", "));
    about->setText(fitted(about, manga["description"], 1000, TEXT));

    const bool favorite = manga["favorite"];
    keep->setText(favorite ? "manga/drop"_i18n : "manga/keep"_i18n);
    keep->setStyle(favorite ? &brls::BUTTONSTYLE_BORDERED : &brls::BUTTONSTYLE_DEFAULT);
    const Json& chapter = manga["next"];
    if (chapter.is_object())
    {
        const bool begun = chapter.value("page", 0) > 0 || manga["unread"] != manga["total"];
        next->setText(begun ? "manga/continue"_i18n : "manga/start"_i18n);
    }
    if (chapter.is_object())
    {
        const int page         = chapter.value("page", 0);
        const std::string name = chapter["name"];
        // A long name must not hide the page.
        const auto with = [page](const std::string& name) { return page > 0 ? brls::getStr("manga/upcoming_at", name, page + 1) : name; };
        const float room = TEXT - 32 - snx::ui::textWidth(with(""), upcoming->getFont(), upcoming->getFontSize());
        upcoming->setText(with(fitted(upcoming, name, 1, room)));
    }
    upcoming->setVisibility(chapter.is_object() ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
    if (!chapter.is_object())
        next->setText(manga["total"] == 0 ? "manga/start"_i18n : "manga/again"_i18n);
    next->setState(manga["total"] == 0 ? brls::ButtonState::DISABLED : brls::ButtonState::ENABLED);
    showChapters();
}

void MangaScreen::showChapters()
{
    std::vector<Item> items = std::exchange(this->items, {});
    const int64_t total = manga["total"];
    std::string words   = words::amount("manga/chapters", total);
    if (static_cast<size_t>(total) > items.size())
        words = brls::getStr("manga/filtered", items.size(), total);
    count->setText(total > 0 ? words : "");
    // An empty label takes half of the screen.
    count->setVisibility(total > 0 ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
    core::log("screen manga: " + std::to_string(items.size()) + " chapters" + (asking ? ", asking the source" : ""));
    if (items.empty())
    {
        list->set({});
        if (asking || (!asked && total == 0))
            place->status()->loading();
        else if (total > 0)
            place->status()->message("manga/all_hidden"_i18n, "", "manga/show_all"_i18n, [this] { setFlags(ONLY_READ | ONLY_UNREAD, 0); });
        else
            place->status()->message("manga/no_chapters"_i18n, "");
        return;
    }
    if (items.size() == list->size())
        list->change(std::move(items));
    else
        list->set(std::move(items), true);
    if (!std::exchange(placed, true) && manga["next"].is_object())
    {
        // The first time, the list opens where the user is, if they have begun.
        const Json& chapters = manga["chapters"];
        for (size_t i = 0; manga["unread"] != manga["total"] && i < chapters.size(); i++)
            if (chapters[i]["id"] == manga["next"]["id"])
                list->focusOn(i);
    }
    place->showContent();
}

void MangaScreen::read()
{
    if (!manga.is_object() || manga["total"] == 0)
        return;
    if (manga["next"].is_object())
        return openReader(manga["next"]["id"]);
    // All read: from the start again.
    const Json& chapters = manga["chapters"];
    if (!chapters.empty())
        openReader((manga["chapter_flags"].get<int64_t>() & ASCENDING ? chapters.front() : chapters.back())["id"]);
}

void MangaScreen::favorite()
{
    if (!manga.is_object())
        return;
    const bool on     = !manga["favorite"].get<bool>();
    const auto change = [this, on] {
        requests.send({ { "request", "favorite" }, { "manga", id }, { "on", on } }, [this, on](const Json& event) {
            if (failed(event))
                return complain(event);
            popups::message(on ? "manga/kept"_i18n : "manga/dropped"_i18n);
            load(false);
        });
    };
    if (on)
        change();
    else
        popups::ask("manga/drop_question"_i18n, "manga/drop"_i18n, change);
}

void MangaScreen::mark(const std::vector<int64_t>& chapters, bool on)
{
    requests.send({ { "request", "read" }, { "chapters", chapters }, { "on", on } }, [this](const Json& event) {
        complain(event);
        load(false);
    });
}

void MangaScreen::markMenu()
{
    const auto index = list->current();
    if (!index)
        return popups::message("manga/choose_chapter"_i18n);
    const Json& chapters = manga["chapters"];
    const Json& chapter  = chapters[*index];
    const int64_t one    = chapter["id"];
    const bool isRead    = chapter["read"];
    // In reading order, everything before this one: below it, unless the first chapter is on top.
    std::vector<int64_t> before;
    const bool rising = manga["chapter_flags"].get<int64_t>() & ASCENDING;
    for (size_t i = rising ? 0 : *index + 1; i < (rising ? *index : chapters.size()); i++)
        before.push_back(chapters[i]["id"]);
    std::vector<popups::Choice> choices = {
        { isRead ? "manga/mark_unread"_i18n : "manga/mark_read"_i18n, [this, one, isRead] { mark({ one }, !isRead); } },
    };
    if (!before.empty())
        choices.push_back({ "manga/mark_before"_i18n, [this, before] { mark(before, true); } });
    popups::menu(chapter["name"], choices);
}

void MangaScreen::setFlags(int64_t clear, int64_t set)
{
    const int64_t flags = (manga["chapter_flags"].get<int64_t>() & ~clear) | set;
    requests.send({ { "request", "flags" }, { "manga", id }, { "chapters", flags }, { "parts", true } }, [this](const Json& event) {
        if (failed(event))
            return complain(event);
        if (!complete(event))
            return;
        list->set({});
        show(event);
    });
}

void MangaScreen::menu()
{
    if (!manga.is_object())
        return;
    const int64_t flags = manga["chapter_flags"];
    const auto show     = [this, flags] {
        const int selected = flags & ONLY_UNREAD ? 1 : flags & ONLY_READ ? 2 : 0;
        popups::choose("manga/show"_i18n, { "manga/show_all"_i18n, "manga/show_unread"_i18n, "manga/show_read"_i18n }, selected,
            [this](int which) { setFlags(ONLY_UNREAD | ONLY_READ, which == 1 ? ONLY_UNREAD : which == 2 ? ONLY_READ : 0); });
    };
    const auto sort = [this, flags] {
        const int64_t by   = flags & SORT_BY;
        const int selected = by == BY_NUMBER ? 1 : by == BY_DATE ? 2 : 0;
        popups::choose("manga/sort"_i18n, { "manga/by_source"_i18n, "manga/by_number"_i18n, "manga/by_date"_i18n }, selected,
            [this](int which) { setFlags(SORT_BY, which == 1 ? BY_NUMBER : which == 2 ? BY_DATE : 0); });
    };
    popups::menu("manga/more"_i18n,
        { { "manga/refresh"_i18n, [this] { ask(); } },
            { flags & ASCENDING ? "manga/newest_first"_i18n : "manga/oldest_first"_i18n,
                [this, flags] { setFlags(ASCENDING, flags & ASCENDING ? 0 : ASCENDING); } },
            { "manga/sort"_i18n, sort },
            { "manga/show"_i18n, show } });
}
