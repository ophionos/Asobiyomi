#include "manga.hpp"

#include <algorithm>

#include "../images.hpp"
#include "../settings.hpp"
#include "../ui/categories.hpp"
#include "../ui/keeping.hpp"
#include "../ui/moving.hpp"
#include "browse.hpp"
#include "categories.hpp"
#include "cover.hpp"
#include "downloads.hpp"
#include "main_screen.hpp"
#include "ui/TextFit.hpp"
#include "reader.hpp"
#include "source.hpp"
#include "tracking.hpp"
#include "web_page.hpp"

using namespace brls::literals;

// Mihon's numbers for how chapters are shown (crates/asobi-core/src/reading.rs).
static constexpr int64_t ASCENDING = 0x1, ONLY_UNREAD = 0x2, ONLY_READ = 0x4, ONLY_DOWNLOADED = 0x8, NOT_DOWNLOADED = 0x10,
                         ONLY_BOOKMARKED = 0x20, NOT_BOOKMARKED = 0x40, FILTERS = 0x7E,
                         SORT_BY = 0x300, BY_NUMBER = 0x100, BY_DATE = 0x200;

static constexpr float LEFT = 430, TEXT = LEFT - 84, COVER = 144, BESIDE = TEXT - COVER - 16;

MangaScreen::MangaScreen(int64_t id)
    : Screen("")
    , id(id)
    , news("downloads", [this](const Json& event) { downloads(event); })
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

// A text or picture that does something when it is chosen.
static void opens(brls::View* view, const std::string& what, std::function<void()> run)
{
    view->setFocusable(true);
    view->registerAction(what, brls::BUTTON_A, [run](brls::View*) {
        run();
        return true;
    }, false, false, brls::SOUND_CLICK);
    view->addGestureRecognizer(new brls::TapGestureRecognizer(view));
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
    auto* top = new brls::Box(brls::Axis::ROW);
    cover       = new Picture(COVER, COVER * 1.5f);
    cover->setMarginRight(16);
    opens(cover, "manga/cover"_i18n, [this] {
        if (manga.is_object())
            Screen::open(new CoverScreen(id, manga["title"], manga["own_cover"]));
    });
    top->addView(cover);
    auto* beside = new brls::Box(brls::Axis::COLUMN);
    beside->addView(name = text(22, 0));
    beside->addView(people = text(18, 8));
    beside->addView(facts = text(18, 8));
    for (brls::Label* label : { name, people, facts })
        label->setWidth(BESIDE);
    top->addView(beside);
    left->addView(top);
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
    left->addView(expected = text(18, 16));
    left->addView(notes = text(18, 16));
    left->addView(genres = text(18, 16));
    left->addView(about = text(18, 10));
    genres->setTextColor(faint);
    genres->setMinHeight(72); // for a finger
    notes->setMinHeight(72);
    opens(people, "manga/search_source"_i18n, [this] { choosePerson(); });
    opens(notes, "manga/notes_change"_i18n, [this] { writeNotes(); });
    opens(genres, "manga/search_source"_i18n, [this] { chooseGenre(); });
    // Focus on the text scrolls to it.
    about->setFocusable(true);
    left->setDefaultFocusedIndex(1);

    auto* scroll = new brls::ScrollingFrame();
    scroll->setWidth(LEFT);
    scroll->setContentView(left);

    auto* right = new brls::Box(brls::Axis::COLUMN);
    right->setGrow(1);
    above = new brls::Box(brls::Axis::ROW);
    above->setMargins(20, 44, 10, 44);
    above->setVisibility(brls::Visibility::GONE);
    above->addView(count = new brls::Label());
    count->setFontSize(20);
    count->setGrow(1);
    above->addView(order = new brls::Label());
    order->setFontSize(20);
    order->setTextColor(faint);
    right->addView(above);
    list = new List(List::Rows);
    list->onSelect = [this](size_t row) {
        const size_t index = rows.chapterOf[row];
        choosing ? pick(index) : openReader(manga["chapters"][index]["id"]);
    };
    place = new Switcher(list);
    right->addView(place);

    auto* row = new brls::Box(brls::Axis::ROW);
    row->addView(scroll);
    row->addView(right);
    return row;
}

void MangaScreen::onContentAvailable()
{
    button("manga/keep"_i18n, brls::BUTTON_X, [this] { choosing ? pickAll(false) : favorite(); });
    button("manga/mark"_i18n, brls::BUTTON_Y, [this] { markMenu(); });
    button("manga/more"_i18n, brls::BUTTON_BACK, [this] { choosing ? pickAll(true) : menu(); });
    // Not in the bar: the line above the chapters shows both buttons.
    for (const auto which : { brls::BUTTON_LB, brls::BUTTON_RB })
        registerAction("", which, [this](brls::View*) {
            turnOrder();
            return true;
        }, true);
    button("hints/back"_i18n, brls::BUTTON_B, [this] { choosing ? choose(false) : void(brls::Application::popActivity()); });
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
        if (!manga.is_object() || !isLocal())
            web::offer(place->status(), event, { { "manga", id } }, event.value("error", "") == "login", [this] { ask(); });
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
    const bool rising = event.value("chapter_flags", int64_t(0)) & ASCENDING;
    for (const Json& chapter : event["chapters"])
    {
        // A gap is before its chapter in reading order: below it, unless the first chapter is on top.
        const int64_t skipped = chapter["skipped"];
        const auto gap        = [&] {
            if (skipped <= 0)
                return;
            Item note { words::amount("manga/missing", skipped) };
            note.note = true;
            coming.items.push_back(std::move(note));
            coming.chapterOf.push_back(chapters.size());
        };
        if (rising)
            gap();
        coming.rowOf.push_back(coming.items.size());
        coming.chapterOf.push_back(chapters.size());
        coming.items.push_back(itemOf(chapter));
        if (!rising)
            gap();
        chapters.push_back(chapter);
    }
    return event.value("event", "") != "part";
}

Item MangaScreen::itemOf(const Json& chapter) const
{
    Item item { chapter["name"] };
    item.dim                = chapter["read"];
    const std::string date  = words::date(chapter["date"]);
    const std::string group = chapter["scanlators"];
    item.subtitle           = date.empty() || group.empty() ? date + group : brls::getStr("manga/chapter_facts", date, group);
    const int page          = chapter["page"];
    item.detail             = item.dim ? "manga/read"_i18n : page > 0 ? brls::getStr("manga/at_page", page + 1) : "";
    if (chapter["bookmark"].get<bool>())
        item.mark = words::BOOKMARK;
    if (chapter["download"].is_string())
        item.mark += words::downloadMark(chapter["download"]);
    if (fetching.is_object() && fetching.contains("chapter") && fetching["chapter"] == chapter["id"] && fetching["count"].is_number())
        item.detail = brls::getStr("reader/page_of", fetching["done"].get<int>(), fetching["count"].get<int>());
    item.chosen = chosen.count(chapter["id"]) != 0;
    return item;
}

std::optional<size_t> MangaScreen::current() const
{
    const auto row = list->current();
    return row && *row < rows.chapterOf.size() ? std::optional(rows.chapterOf[*row]) : std::nullopt;
}

void MangaScreen::showChapter(size_t index)
{
    if (index < rows.rowOf.size())
        list->change(rows.rowOf[index], itemOf(manga["chapters"][index]));
}

void MangaScreen::downloads(const Json& event)
{
    const Json before = std::exchange(fetching, event);
    if (!manga.is_object() || !manga["chapters"].is_array())
        return;
    Json& chapters = manga["chapters"];
    const bool changed = before.is_object() && before["changes"] != event["changes"];
    // Then other chapters are in the list.
    if (changed && onlyDownloaded())
        return choosing ? void() : load(false);
    if (changed)
        requests.send({ { "request", "download_states" }, { "manga", id } }, [this](const Json& event) {
            if (failed(event))
                return;
            Json& chapters = manga["chapters"];
            for (size_t i = 0; i < chapters.size(); i++)
            {
                const auto state = event["states"].find(std::to_string(chapters[i]["id"].get<int64_t>()));
                const Json now   = state == event["states"].end() ? Json() : *state;
                if (now == chapters[i]["download"])
                    continue;
                chapters[i]["download"] = now;
                showChapter(i);
            }
        });
    if (event.contains("chapter") && event["manga"] == id)
        for (size_t i = 0; i < chapters.size(); i++)
            if (chapters[i]["id"] == event["chapter"])
                showChapter(i);
}

void MangaScreen::show(const Json& event)
{
    manga             = event;
    manga["chapters"] = std::exchange(chapters, Json::array());
    frame->setTitle(manga["title"]);
    snx::ui::setFitted(name, fitted(name, manga["title"], 5));
    cover->show(images::cover(id));
    const std::string author = manga["author"], artist = manga["artist"];
    const std::string both   = author == artist || artist.empty() ? author : author + ", " + artist;
    snx::ui::setFitted(people, fitted(people, both, 2));
    people->setVisibility(both.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    const std::string known  = words::find("manga/status/" + std::to_string(manga["status"].get<int>()));
    const std::string source = words::source(manga["source_name"]);
    facts->setText(known.empty() ? source : brls::getStr("manga/facts", known, source));
    const bool guessed = manga["expected"].is_number();
    if (guessed)
        expected->setText(brls::getStr("manga/expected", words::day(manga["expected"])));
    expected->setVisibility(guessed ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
    genres->setText(joined(manga["genres"], ", "));
    genres->setVisibility(manga["genres"].empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    const std::string own = manga["notes_shown"];
    notes->setText(fitted(notes, brls::getStr("manga/your_notes", own), 1000, TEXT));
    notes->setVisibility(own.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    about->setText(fitted(about, manga["description"], 1000, TEXT));

    const bool favorite = manga["favorite"];
    keep->setText(favorite ? "manga/drop"_i18n : "manga/keep"_i18n);
    sayButtons();
    keep->setStyle(favorite ? &brls::BUTTONSTYLE_BORDERED : &brls::BUTTONSTYLE_DEFAULT);
    const Json& chapter = manga["next"];
    if (chapter.is_object())
    {
        const bool begun = chapter.value("page", 0) > 0 || manga["begun"];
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
    // None to go on with, and none to start again with.
    const bool nothing = manga["total"] == 0 || (!chapter.is_object() && manga["chapters"].empty());
    if (!chapter.is_object())
        next->setText(!nothing ? "manga/again"_i18n : manga["begun"] ? "manga/continue"_i18n : "manga/start"_i18n);
    next->setState(nothing ? brls::ButtonState::DISABLED : brls::ButtonState::ENABLED);
    showChapters();
}

// The whole app shows only those. Files of the user's own are always there.
bool MangaScreen::onlyDownloaded() const
{
    return settings::downloadedOnly() && !isLocal();
}

std::string MangaScreen::unreadable() const
{
    // As many as fit.
    constexpr size_t MOST = 8;
    const Json& files = manga["unreadable"];
    std::string all;
    for (size_t i = 0; i < files.size() && i < MOST; i++)
    {
        const std::string name = files[i]["name"], why = files[i]["why"];
        const bool known       = why == "novel_file" || why == "locked_file" || why == "file_memory";
        all += (i ? "\n" : "") + (known ? brls::getStr("manga/why/" + why, name) : name);
    }
    return files.size() > MOST ? all + "\n…" : all;
}

void MangaScreen::showChapters()
{
    rows               = std::exchange(coming, {});
    const size_t shown = rows.rowOf.size();
    const int64_t total = manga["total"];
    std::string words   = words::amount("manga/chapters", total);
    if (static_cast<size_t>(total) > shown)
        words = brls::getStr("manga/filtered", shown, total);
    if (onlyDownloaded())
        words = brls::getStr("manga/chapter_facts", words, "manga/only_downloaded"_i18n);
    if (manga["incognito"])
        words = brls::getStr("manga/chapter_facts", words, "reader/incognito"_i18n);
    const int64_t hidden = manga["hidden"];
    if (hidden > 0)
        words = brls::getStr("manga/chapter_facts", words, words::amount("manga/hidden", hidden));
    const int64_t missing = manga["missing"];
    if (missing > 0)
        words = brls::getStr("manga/chapter_facts", words, words::amount("manga/missing", missing));
    if (const size_t wrong = manga["unreadable"].size(); wrong > 0)
        words = brls::getStr("manga/chapter_facts", words, words::amount("manga/unreadable", wrong));
    if (choosing)
        words = words::amount("manga/chosen", static_cast<int64_t>(chosen.size()));
    const bool rising = manga["chapter_flags"].get<int64_t>() & ASCENDING;
    count->setText(words);
    order->setText("\uE0E4 \uE0E5  " + (rising ? "manga/oldest_first"_i18n : "manga/newest_first"_i18n)); // L and R
    above->setVisibility(total + hidden > 0 ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
    core::log("screen manga: " + std::to_string(shown) + " chapters" + (asking ? ", asking the source" : "")
        + (rising ? ", oldest first" : ", newest first") + (missing > 0 ? ", " + std::to_string(missing) + " missing" : "")
        + (hidden > 0 ? ", " + std::to_string(hidden) + " hidden" : ""));
    if (shown == 0)
    {
        list->set({});
        if (asking || (!asked && total + hidden == 0))
            place->status()->loading();
        else if (total > 0 && onlyDownloaded())
            place->status()->message("manga/none_downloaded"_i18n, "", "library/show_everything"_i18n, [this] {
                MainScreen::showOnlyDownloaded(false);
                load(false);
            });
        else if (total > 0)
            place->status()->message("manga/all_hidden"_i18n, "", "manga/show_all"_i18n, [this] { setFlags(FILTERS, 0); });
        else if (hidden > 0)
            place->status()->message("manga/all_by_hidden"_i18n, "", "manga/hide_groups"_i18n, [this] { chooseGroups(); });
        else
            place->status()->message("manga/no_chapters"_i18n, unreadable());
        return;
    }
    if (rows.items.size() == list->size())
        list->change(std::move(rows.items));
    else
        list->set(std::move(rows.items), true);
    if (!std::exchange(placed, true) && manga["next"].is_object())
    {
        // The first time, the list opens where the user is, if they have begun.
        const Json& chapters = manga["chapters"];
        for (size_t i = 0; manga["begun"] && i < chapters.size(); i++)
            if (chapters[i]["id"] == manga["next"]["id"])
                list->focusOn(rows.rowOf[i]);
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
    if (manga.is_object())
        keeping::turn(requests, id, manga, [this](bool) { load(false); });
}

// The source's own list of what fits: a genre, or someone's name.
void MangaScreen::searchSource(const std::string& text, bool genre)
{
    requests.send({ { "request", "sources" } }, [this, text, genre](const Json& event) {
        if (failed(event))
            return complain(event);
        for (const Json& source : words::sources(event))
            if (source["id"] == manga["source"])
                return Screen::open(new SourceScreen(source, text, genre));
        popups::message("errors/not_installed"_i18n);
    });
}

void MangaScreen::choosePerson()
{
    if (!manga.is_object())
        return;
    std::vector<popups::Choice> choices;
    for (const char* who : { "author", "artist" })
        if (const std::string name = manga[who]; !name.empty() && (choices.empty() || choices[0].label != name))
            choices.push_back({ name, [this, name] { searchSource(name, false); } });
    if (choices.size() == 1)
        choices[0].run();
    else if (!choices.empty())
        popups::menu("manga/search_people"_i18n, choices);
}

void MangaScreen::chooseGenre()
{
    if (!manga.is_object())
        return;
    std::vector<popups::Choice> choices;
    for (const std::string name : manga["genres"])
        choices.push_back({ name, [this, name] { searchSource(name, true); } });
    if (!choices.empty())
        popups::menu("manga/search_genre"_i18n, choices);
}

void MangaScreen::mark(const std::vector<int64_t>& chapters, bool on)
{
    change({ { "request", "read" }, { "chapters", chapters }, { "on", on } });
}

void MangaScreen::change(Json request)
{
    requests.send(request, [this](const Json& event) {
        complain(event);
        load(false);
    });
}

void MangaScreen::choose(bool on)
{
    choosing = on;
    chosen.clear();
    core::log(on ? "choosing chapters" : "chose chapters");
    if (!on)
        load(false);
    sayButtons();
}

void MangaScreen::pick(size_t index)
{
    const Json& chapter = manga["chapters"][index];
    if (!chosen.erase(chapter["id"]))
        chosen.insert(chapter["id"].get<int64_t>());
    showChapter(index);
    sayChosen();
}

void MangaScreen::pickAll(bool around)
{
    const Json& chapters = manga["chapters"];
    for (size_t i = 0; i < chapters.size(); i++)
    {
        const int64_t one = chapters[i]["id"];
        if (!around || !chosen.erase(one))
            chosen.insert(one);
    }
    showFrom(0);
    sayChosen();
}

void MangaScreen::showFrom(size_t index)
{
    std::vector<std::pair<size_t, Item>> items;
    for (size_t i = index; i < rows.rowOf.size(); i++)
        items.emplace_back(rows.rowOf[i], itemOf(manga["chapters"][i]));
    list->change(std::move(items));
}

void MangaScreen::sayChosen()
{
    count->setText(words::amount("manga/chosen", static_cast<int64_t>(chosen.size())));
}

// What the buttons do now.
void MangaScreen::sayButtons()
{
    const bool favorite = manga.is_object() && manga["favorite"].get<bool>();
    hint(brls::BUTTON_X, choosing ? "manga/choose_all"_i18n : favorite ? "manga/drop"_i18n : "manga/keep"_i18n);
    hint(brls::BUTTON_BACK, choosing ? "library/choose_others"_i18n : "manga/more"_i18n);
    hint(brls::BUTTON_Y, choosing ? "manga/with_these"_i18n : "manga/mark"_i18n);
    hint(brls::BUTTON_B, choosing ? "manga/choose_none"_i18n : "hints/back"_i18n);
}

void MangaScreen::chosenMenu()
{
    const auto index     = current();
    const Json& chapters = manga["chapters"];
    const auto with      = [this](Json request) {
        return [this, request]() mutable {
            request["chapters"] = chosen;
            choosing            = false;
            chosen.clear();
            sayButtons();
            change(request);
        };
    };
    std::vector<popups::Choice> choices;
    if (!chosen.empty())
        choices = {
            { "manga/mark_read"_i18n, with({ { "request", "read" }, { "on", true } }) },
            { "manga/mark_unread"_i18n, with({ { "request", "read" }, { "on", false } }) },
            { "manga/bookmark"_i18n, with({ { "request", "bookmark" }, { "on", true } }) },
            { "manga/no_bookmark"_i18n, with({ { "request", "bookmark" }, { "on", false } }) },
        };
    if (!chosen.empty() && !isLocal())
    {
        choices.push_back({ "downloads/download"_i18n, with({ { "request", "download" } }) });
        choices.push_back({ "downloads/remove"_i18n, with({ { "request", "remove_downloads" } }) });
    }
    if (index && *index + 1 < chapters.size())
        choices.push_back({ "manga/choose_below"_i18n, [this, from = *index] {
                               const Json& chapters = manga["chapters"];
                               for (size_t i = from; i < chapters.size(); i++)
                                   chosen.insert(chapters[i]["id"].get<int64_t>());
                               showFrom(from);
                               sayChosen();
                           } });
    if (choices.empty())
        return popups::message("manga/choose_chapter"_i18n);
    popups::menu(words::amount("manga/chosen", static_cast<int64_t>(chosen.size())), choices);
}

void MangaScreen::markMenu()
{
    if (choosing)
        return chosenMenu();
    const auto index = current();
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
    const bool bookmark = chapter["bookmark"];
    choices.push_back({ bookmark ? "manga/no_bookmark"_i18n : "manga/bookmark"_i18n,
        [this, one, bookmark] { change({ { "request", "bookmark" }, { "chapters", { one } }, { "on", !bookmark } }); } });
    const std::string download = chapter["download"].is_string() ? chapter["download"] : "";
    const bool there = download == "there", waits = download == "waiting";
    if (!isLocal())
        choices.push_back({ there ? "downloads/remove"_i18n : waits ? "downloads/cancel"_i18n : "downloads/download"_i18n, [this, one, there, waits] {
                           change({ { "request", there ? "remove_downloads" : waits ? "cancel_downloads" : "download" }, { "chapters", { one } } });
                       } });
    if (!isLocal())
        choices.push_back({ "web/open"_i18n, [one] { web::open({ { "chapter", one } }); } });
    choices.push_back({ "manga/choose_several"_i18n, [this, at = *index] {
                           choose(true);
                           pick(at);
                       } });
    popups::menu(chapter["name"], choices);
}

void MangaScreen::setFlags(int64_t clear, int64_t set)
{
    const int64_t flags = (manga["chapter_flags"].get<int64_t>() & ~clear) | set;
    showWith({ { "request", "flags" }, { "manga", id }, { "chapters", flags } });
}

void MangaScreen::showWith(Json request)
{
    request["parts"] = true;
    requests.send(request, [this](const Json& event) {
        if (!failed(event) && !complete(event))
            return;
        turning = false;
        if (failed(event))
            return complain(event);
        list->set({});
        show(event);
    });
}

// Those whose chapters the user doesn't want to see.
void MangaScreen::chooseGroups()
{
    std::vector<std::string> names, labels;
    std::vector<bool> hidden;
    for (const Json& group : manga["groups"])
    {
        names.push_back(group["name"]);
        labels.push_back(brls::getStr("manga/chapter_facts", names.back(), words::amount("manga/chapters", group["chapters"])));
        hidden.push_back(group["hidden"]);
    }
    popups::chooseMany("manga/hide_groups_title"_i18n, labels, hidden, [this, names, before = hidden](const std::vector<bool>& hidden) {
        if (hidden == before)
            return;
        Json groups = Json::array();
        for (size_t i = 0; i < names.size(); i++)
            if (hidden[i])
                groups.push_back(names[i]);
        showWith({ { "request", "hide_groups" }, { "manga", id }, { "groups", groups } });
    });
}

void MangaScreen::writeNotes()
{
    if (!manga.is_object())
        return;
    popups::notes("manga/notes"_i18n, manga["notes"], [this, there = std::weak_ptr<bool>(alive)](const std::string& text) {
        if (!there.expired())
            change({ { "request", "notes" }, { "manga", id }, { "text", text } });
    });
}

void MangaScreen::turnOrder()
{
    // Not again before the list has turned: the second press would ask for the same order as the first.
    if (!manga.is_object() || manga["total"] == 0 || turning)
        return;
    turning = true;
    setFlags(ASCENDING, manga["chapter_flags"].get<int64_t>() & ASCENDING ? 0 : ASCENDING);
}

void MangaScreen::menu()
{
    if (!manga.is_object())
        return;
    const int64_t flags = manga["chapter_flags"];
    const auto show = [this, flags] {
        // Each: only these, or only the others.
        static const std::pair<int64_t, int64_t> WHICH[] = { { ONLY_UNREAD, ONLY_READ }, { ONLY_BOOKMARKED, NOT_BOOKMARKED }, { ONLY_DOWNLOADED, NOT_DOWNLOADED } };
        std::vector<int> states;
        for (const auto& [only, others] : WHICH)
            states.push_back(flags & only ? 1 : flags & others ? 2 : 0);
        popups::chooseStates("manga/show"_i18n, { "manga/show_unread"_i18n, "manga/show_bookmarked"_i18n, "manga/show_downloaded"_i18n }, states,
            [this, before = states](const std::vector<int>& states) {
                int64_t set = 0;
                for (size_t i = 0; i < states.size(); i++)
                    set |= states[i] == 1 ? WHICH[i].first : states[i] == 2 ? WHICH[i].second : 0;
                if (states != before)
                    setFlags(FILTERS, set);
            });
    };
    const auto sort = [this, flags] {
        const int64_t by   = flags & SORT_BY;
        const int selected = by == BY_NUMBER ? 1 : by == BY_DATE ? 2 : 0;
        popups::choose("manga/sort"_i18n, { "manga/by_source"_i18n, "manga/by_number"_i18n, "manga/by_date"_i18n }, selected,
            [this](int which) { setFlags(SORT_BY, which == 1 ? BY_NUMBER : which == 2 ? BY_DATE : 0); });
    };
    // The order has L and R too.
    const auto list = [this, flags, sort, show] {
        std::vector<popups::Choice> choices = { { "manga/show"_i18n, show } };
        if (!manga["groups"].empty())
            choices.push_back({ "manga/hide_groups"_i18n, [this] { chooseGroups(); } });
        choices.push_back({ "manga/sort"_i18n, sort });
        choices.push_back({ flags & ASCENDING ? "manga/newest_first"_i18n : "manga/oldest_first"_i18n, [this] { turnOrder(); } });
        choices.push_back({ "manga/for_all"_i18n, [this] { forAll(); } });
        popups::menu("manga/list"_i18n, choices);
    };
    std::vector<popups::Choice> choices = { DownloadsScreen::entry() };
    if (!isLocal())
        choices.push_back({ "downloads/menu"_i18n, [this] { downloadMenu(); } });
    choices.push_back({ "manga/list"_i18n, list });
    if (!manga["unreadable"].empty())
        choices.push_back({ "manga/show_unreadable"_i18n, [this] { popups::inform(brls::getStr("manga/unreadable_files", unreadable())); } });
    if (manga["favorite"].get<bool>())
    {
        choices.push_back({ "categories/choose"_i18n, [this] {
                               categories::choose(requests, { id }, "hints/save"_i18n,
                                   [this](const Json& add, const Json& remove) {
                                       requests.send({ { "request", "categorize" }, { "manga", { id } }, { "add", add }, { "remove", remove } }, complain);
                                   },
                                   [] { Screen::open(new CategoriesScreen()); });
                           } });
    }
    choices.push_back({ "manga/notes"_i18n, [this] { writeNotes(); } });
    choices.push_back({ "tracking/title"_i18n, [this] { Screen::open(new TrackingScreen(id, manga["title"])); } });
    if (manga["favorite"].get<bool>())
        choices.push_back({ "moving/title"_i18n, [this] { move(); } });
    if (!isLocal())
        choices.push_back({ "web/open"_i18n, [this] { web::open({ { "manga", id } }); } });
    choices.push_back({ "manga/refresh"_i18n, [this] { ask(); } });
    popups::menu("manga/more"_i18n, choices);
}

// To another source. This screen then shows the manga there.
void MangaScreen::move()
{
    const auto moved = [this](int64_t to) {
        id    = to;
        manga = Json();
        asked = placed = false;
        list->set({});
    };
    searchEverywhere(requests, manga["title"], std::make_shared<moving::Plan>(moving::Plan { id, this, moved }));
}

// The order and filter of this manga's chapters for others too.
void MangaScreen::forAll()
{
    const auto use = [this](bool library) {
        return [this, library] {
            requests.send({ { "request", "chapter_defaults" }, { "manga", id }, { "library", library } },
                [](const Json& event) { failed(event) ? complain(event) : popups::message("manga/for_all_done"_i18n); });
        };
    };
    popups::menu("manga/for_all_question"_i18n, { { "manga/for_new"_i18n, use(false) }, { "manga/for_library"_i18n, use(true) } });
}

void MangaScreen::downloadMenu()
{
    std::vector<popups::Choice> choices;
    const auto fetch = [this](int count) {
        return [this, count] {
            requests.send({ { "request", "download" }, { "manga", id }, { "next", count } }, [](const Json& event) {
                failed(event) ? complain(event) : popups::message(words::amount("downloads/added", event["count"]));
            });
        };
    };
    choices.push_back({ "downloads/next_one"_i18n, fetch(1) });
    for (const int count : { 5, 10 })
        choices.push_back({ brls::getStr("downloads/next_some", count), fetch(count) });
    choices.push_back({ "downloads/unread"_i18n, fetch(0) });
    choices.push_back({ "downloads/remove_read"_i18n, [this] { change({ { "request", "remove_downloads" }, { "manga", id }, { "read", true } }); } });
    choices.push_back({ "downloads/remove_all"_i18n, [this] {
                           popups::ask("downloads/remove_question"_i18n, "hints/delete"_i18n,
                               [this] { change({ { "request", "remove_downloads" }, { "manga", id } }); });
                       } });
    popups::menu("downloads/menu"_i18n, choices);
}
