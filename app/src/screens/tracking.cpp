#include "tracking.hpp"

#include <algorithm>
#include <cstdlib>

#include "../images.hpp"
#include "../ui/day_picker.hpp"

using namespace brls::literals;

static const char* const STATUSES[] = { "reading", "completed", "on_hold", "dropped", "planned", "rereading" };

// 8 for 8.0, but 7.5.
static std::string decimal(double number)
{
    return fmt::format("{:g}", number);
}

static std::string joined(const std::string& before, const std::string& after)
{
    return before.empty() ? after : after.empty() ? before : brls::getStr("tracking/facts", before, after);
}

static void openLogin(const Json& tracker)
{
    if (tracker["password"].get<bool>())
        Screen::open(new PasswordScreen(tracker));
    else
        Screen::open(new LoginScreen(tracker));
}

AccountsScreen::AccountsScreen()
    : Screen("tracking/title"_i18n)
{
}

brls::View* AccountsScreen::content()
{
    list           = new List(List::Rows);
    list->onSelect = [this](size_t index) {
        const Json tracker = trackers[index];
        if (tracker["user"].is_null() || tracker["ended"].get<bool>())
            return openLogin(tracker);
        popups::ask(brls::getStr("tracking/log_out_question", tracker["name"].get<std::string>()), "tracking/log_out"_i18n, [this, tracker] {
            requests.send({ { "request", "track_logout" }, { "service", tracker["service"] } }, [this](const Json& event) {
                complain(event);
                load();
            });
        });
    };
    return place = new Switcher(list);
}

void AccountsScreen::onContentAvailable()
{
    load();
}

void AccountsScreen::onResume()
{
    load();
}

void AccountsScreen::load()
{
    requests.send({ { "request", "trackers" } }, [this](const Json& event) {
        if (failed(event))
            return place->status()->error("accounts", event, [this] { load(); });
        trackers = event["trackers"];
        std::vector<Item> items;
        for (const Json& one : trackers)
        {
            Item item { one["name"] };
            item.subtitle = one["user"].is_null() ? "tracking/not_logged_in"_i18n
                : one["ended"].get<bool>()        ? "tracking/ended"_i18n
                                                  : brls::getStr("tracking/user", one["user"].get<std::string>());
            if (one["waiting"] > 0)
                item.detail = words::amount("tracking/waiting", one["waiting"]);
            items.push_back(item);
        }
        Item note { "tracking/note"_i18n };
        note.note = true;
        items.push_back(note);
        core::log("screen accounts: " + std::to_string(trackers.size()));
        list->set(std::move(items), true);
        place->showContent();
    });
}

LoginScreen::LoginScreen(const Json& tracker)
    : Screen(brls::getStr("tracking/login/title", tracker["name"].get<std::string>()))
    , tracker(tracker)
    , name(tracker["name"])
{
}

brls::View* LoginScreen::content()
{
    brls::Box* box;
    brls::ScrollingFrame* scroll = column(box);
    const auto text              = [box](const std::string& words, float size, float below) {
        auto* label = new brls::Label();
        label->setText(words);
        label->setFontSize(size);
        label->setMarginBottom(below);
        box->addView(label);
        return label;
    };
    text("tracking/login/address"_i18n, 24, 24);
    address = text("", 44, 32);
    // Something must have the focus, or B does nothing.
    address->setFocusable(true);
    address->setHideHighlight(true);
    text(brls::getStr("tracking/login/steps", name), 24, 48);
    progress = text("tracking/login/wait"_i18n, 24, 0);
    progress->setTextColor(brls::Application::getTheme()["asobi/faint"]);
    return place = new Switcher(scroll);
}

void LoginScreen::onContentAvailable()
{
    ask();
}

void LoginScreen::ask()
{
    place->status()->loading();
    Json words;
    for (const char* word : { "title", "open", "button", "sent" })
        words[word] = brls::getStr("tracking/page/" + std::string(word), name);
    const std::string service = tracker["service"];
    words["paste"]            = brls::getStr("tracking/page/paste/" + service);
    requests.send({ { "request", "track_door" }, { "service", tracker["service"] }, { "words", words } }, [this, service](const Json& event) {
        // As after the console slept.
        if (failed(event))
            return place->status()->error("login", event, [this] { ask(); });
        if (event.contains("address"))
        {
            const std::string at = event["address"];
            address->setText("http://" + at);
            place->showContent();
            // Of no use to anyone afterwards: the number in it is another one each time.
            core::log("screen login: " + at);
        }
        else if (event["event"] == "part")
        {
            // Without a network it isn't the user's fault.
            const bool wrong = event["error"] == "login_ended";
            progress->setText(wrong ? brls::getStr("tracking/login/refused/" + service) : words::problem(event).title);
            core::log("login: refused, " + event.value("error", ""));
        }
        else
        {
            popups::message(brls::getStr("tracking/logged_in", name, event["user"].get<std::string>()));
            brls::Application::popActivity();
        }
    });
}

PasswordScreen::PasswordScreen(const Json& tracker)
    : Screen(brls::getStr("tracking/login/title", tracker["name"].get<std::string>()))
    , service(tracker["service"])
    , name(tracker["name"])
{
}

brls::View* PasswordScreen::content()
{
    list           = new List(List::Rows);
    list->onSelect = [this](size_t index) { choose(index); };
    return place = new Switcher(list);
}

void PasswordScreen::onContentAvailable()
{
    show();
    core::log("screen password");
}

void PasswordScreen::show()
{
    Item first { "tracking/password/name"_i18n }, second { "tracking/password/password"_i18n }, third { "tracking/password/log_in"_i18n };
    first.detail = user;
    // Always as many, so that they don't tell its length.
    second.detail = password.empty() ? "" : "••••••••";
    third.dim     = user.empty() || password.empty();
    std::vector<Item> items { first, second, third };
    // A remark has one line.
    for (const std::string& words : { brls::getStr("tracking/password/safe", name), brls::getStr("tracking/password/account", name),
             brls::getStr("tracking/password/credit", name) })
    {
        Item note { words };
        note.note = true;
        items.push_back(note);
    }
    list->set(std::move(items), true);
    place->showContent();
}

void PasswordScreen::choose(size_t index)
{
    if (index == 0)
        popups::keyboard("tracking/password/name"_i18n, user, [this](const std::string& typed) {
            user = typed;
            show();
        });
    else if (index == 1)
        popups::password("tracking/password/password"_i18n, [this](const std::string& typed) {
            password = typed;
            show();
        });
    else if (!user.empty() && !password.empty())
        logIn();
}

void PasswordScreen::logIn()
{
    place->status()->loading();
    requests.send({ { "request", "track_login" }, { "service", service }, { "user", user }, { "password", password } }, [this](const Json& event) {
        if (failed(event))
        {
            show();
            core::log("login: refused, " + event.value("error", ""));
            if (event["error"] == "login_ended")
                return popups::inform(brls::getStr("tracking/password/refused", name));
            return complain(event);
        }
        popups::message(brls::getStr("tracking/logged_in", name, event["user"].get<std::string>()));
        brls::Application::popActivity();
    });
}

TrackingScreen::TrackingScreen(int64_t manga, const std::string& title)
    : Screen("tracking/title"_i18n)
    , news("tracked",
          [this](const Json& event) {
              if (event["manga"] == this->manga)
                  load(false);
          })
    , manga(manga)
    , name(title)
{
}

brls::View* TrackingScreen::content()
{
    list           = new List(List::Rows);
    list->onSelect = [this](size_t index) { choose(index); };
    return place = new Switcher(list);
}

void TrackingScreen::onContentAvailable()
{
    load(true);
}

void TrackingScreen::onResume()
{
    load(false);
}

// What is known here comes at once. With `refresh`, what the services say follows.
void TrackingScreen::load(bool refresh)
{
    requests.send({ { "request", "trackers" } }, [this, refresh](const Json& event) {
        if (failed(event))
            return place->status()->error("tracking", event, [this] { load(true); });
        trackers = event["trackers"];
        send({ { "request", "tracks" }, { "manga", manga } });
        if (refresh)
            send({ { "request", "tracks" }, { "manga", manga }, { "refresh", true } });
    });
}

void TrackingScreen::send(Json request)
{
    requests.send(request, [this](const Json& event) {
        if (failed(event))
            return complain(event);
        tracks = event["tracks"];
        show();
    });
}

static const Json* trackAt(const Json& tracks, const Json& tracker)
{
    const auto found = std::find_if(tracks.begin(), tracks.end(), [&tracker](const Json& t) { return t["service"] == tracker["service"]; });
    return found == tracks.end() ? nullptr : &*found;
}

void TrackingScreen::show()
{
    std::vector<Item> items;
    for (const Json& tracker : trackers)
    {
        Item item { tracker["name"] };
        if (const Json* track = trackAt(tracks, tracker))
        {
            const std::string read = decimal((*track)["read"]);
            const int64_t total    = (*track)["total"];
            item.subtitle          = (*track)["title"];
            item.detail            = joined(brls::getStr("tracking/status/" + (*track)["status"].get<std::string>()),
                           total > 0 ? brls::getStr("tracking/read_of", read, total) : brls::getStr("tracking/read", read));
            if ((*track)["score"] > 0)
                item.detail = joined(item.detail, brls::getStr("tracking/score", decimal((*track)["score"].get<int>() / 10.0)));
            if (track->value("private", false))
                item.detail = joined(item.detail, "tracking/private"_i18n);
            if ((*track)["waiting"].get<bool>())
                item.subtitle = joined("tracking/not_sent"_i18n, item.subtitle);
            core::log("tracking: " + item.detail);
        }
        else
            item.subtitle = tracker["user"].is_null() ? "tracking/not_logged_in"_i18n : "tracking/not_linked"_i18n;
        items.push_back(item);
    }
    core::log("screen tracking: " + std::to_string(tracks.size()));
    list->set(std::move(items), true);
    place->showContent();
}

void TrackingScreen::find(const Json& tracker)
{
    Screen::open(new TrackFindScreen(manga, tracker, name));
}

void TrackingScreen::set(const Json& service, const char* what, const Json& value)
{
    send({ { "request", "track_set" }, { "manga", manga }, { "service", service }, { what, value } });
}

void TrackingScreen::choose(size_t index)
{
    const Json tracker = trackers[index];
    const Json service = tracker["service"];
    const Json* found  = trackAt(tracks, tracker);
    const bool in      = !tracker["user"].is_null() && !tracker["ended"].get<bool>();
    if (!found)
        return in ? find(tracker) : openLogin(tracker);
    const Json track  = *found;
    const auto status = [this, track, service, rereads = tracker["rereads"].get<bool>()] {
        std::vector<std::string> names;
        int now = 0;
        for (const char* one : STATUSES)
        {
            // The last one.
            if (!rereads && one == std::string("rereading"))
                continue;
            if (track["status"] == one)
                now = static_cast<int>(names.size());
            names.push_back(brls::getStr("tracking/status/" + std::string(one)));
        }
        popups::choose("tracking/status/title"_i18n, names, now, [this, service](int which) { set(service, "status", STATUSES[which]); });
    };
    const auto read = [this, track, service] {
        popups::keyboard("tracking/set_read"_i18n, decimal(track["read"]), [this, service](const std::string& typed) {
            char* end          = nullptr;
            const double count = std::strtod(typed.c_str(), &end);
            if (end != typed.c_str() && count >= 0 && count < 100000)
                set(service, "read", count);
        });
    };
    const auto score = [this, track, service] {
        std::vector<std::string> names { "tracking/no_score"_i18n };
        for (int i = 10; i > 0; i--)
            names.push_back(std::to_string(i));
        const int now = (track["score"].get<int>() + 5) / 10;
        popups::choose("tracking/set_score"_i18n, names, now == 0 ? 0 : 11 - now,
            [this, service](int which) { set(service, "score", which == 0 ? 0 : (11 - which) * 10); });
    };
    const auto unlink = [this, service, tracker, in] {
        const auto run = [this, service](bool there) {
            return [this, service, there] { send({ { "request", "untrack" }, { "manga", manga }, { "service", service }, { "there", there } }); };
        };
        std::vector<popups::Choice> answers { { "tracking/keep_there"_i18n, run(false) } };
        if (in)
            answers.push_back({ "tracking/remove_there"_i18n, run(true) });
        popups::ask(brls::getStr("tracking/unlink_question", tracker["name"].get<std::string>()), answers);
    };
    const int points = track["score"];
    std::vector<popups::Row> choices { { "tracking/status/title"_i18n, brls::getStr("tracking/status/" + track["status"].get<std::string>()), status },
        { "tracking/set_read"_i18n, decimal(track["read"]), read },
        { "tracking/set_score"_i18n, points == 0 ? "tracking/no_score"_i18n : decimal(points / 10.0), score } };
    // Only what the service has.
    for (const char* which : { "started", "finished" })
    {
        if (!track.contains(which))
            continue;
        const std::string title = brls::getStr("tracking/set_" + std::string(which)), now = track[which].is_string() ? track[which].get<std::string>() : "";
        choices.push_back({ title, now.empty() ? "dates/none"_i18n : day_picker::shown(now), [this, which, title, now, service, track] {
                               day_picker::ask(title, now, track["undated"], [this, which, service](const std::string& day) {
                                   set(service, which, day.empty() ? Json() : Json(day));
                               });
                           } });
    }
    if (track.contains("private"))
        choices.push_back({ "tracking/private_menu"_i18n, track["private"].get<bool>() ? "hints/on"_i18n : "hints/off"_i18n, [this, service, track] {
                               set(service, "private", !track["private"].get<bool>());
                           } });
    if (in)
        choices.push_back({ "tracking/link_other"_i18n, "", [this, tracker] { find(tracker); } });
    else
        choices.push_back({ brls::getStr("tracking/login/title", tracker["name"].get<std::string>()), "", [tracker] { openLogin(tracker); } });
    choices.push_back({ "tracking/unlink"_i18n, "", unlink });
    popups::menu(track["title"], choices);
}

TrackFindScreen::TrackFindScreen(int64_t manga, const Json& service, const std::string& query)
    : Screen(brls::getStr("tracking/results", query))
    , manga(manga)
    , service(service)
    , query(query)
{
}

brls::View* TrackFindScreen::content()
{
    list           = new List(List::RowsWithCovers);
    list->onSelect = [this](size_t index) {
        place->status()->loading();
        requests.send({ { "request", "track" }, { "manga", manga }, { "service", service["service"] }, { "id", found[index]["id"] } },
            [this](const Json& event) {
                if (failed(event))
                    return place->status()->error("track", event, [this] { load(); });
                popups::message("tracking/linked"_i18n);
                brls::Application::popActivity();
            });
    };
    return place = new Switcher(list);
}

void TrackFindScreen::onContentAvailable()
{
    button("tracking/search"_i18n, brls::BUTTON_X, [this] { change(); });
    load();
}

void TrackFindScreen::change()
{
    popups::keyboard("tracking/search"_i18n, query, [this](const std::string& typed) {
        if (typed.empty())
            return;
        query = typed;
        frame->setTitle(brls::getStr("tracking/results", query));
        load();
    });
}

void TrackFindScreen::load()
{
    place->status()->loading();
    requests.cancelAll();
    requests.send({ { "request", "track_find" }, { "service", service["service"] }, { "query", query } }, [this](const Json& event) {
        if (failed(event))
            return place->status()->error("track find", event, [this] { load(); });
        found = event["found"];
        std::vector<Item> items;
        for (const Json& one : found)
        {
            Item item { one["title"] };
            // A kind that has no name here is shown as the service writes it.
            const std::string kind = one["kind"], label = words::find("tracking/kinds/" + kind);
            item.subtitle          = joined(label.empty() ? kind : label, one["year"] > 0 ? std::to_string(one["year"].get<int>()) : "");
            if (one["chapters"] > 0)
                item.subtitle = joined(item.subtitle, words::amount("tracking/chapters", one["chapters"]));
            if (const std::string cover = one["cover"]; !cover.empty())
                item.picture = images::listed(cover);
            items.push_back(item);
        }
        core::log("screen track find: " + std::to_string(items.size()));
        if (items.empty())
            return place->status()->message("tracking/none"_i18n, "tracking/none_hint"_i18n, "tracking/search"_i18n, [this] { change(); });
        list->set(std::move(items));
        place->showContent();
    });
}
