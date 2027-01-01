#include "moving.hpp"

#include "../images.hpp"
#include "../screens/screen.hpp"

using namespace brls::literals;

namespace moving
{

static std::string facts(const Json& side)
{
    const std::string source = words::source(side["source_name"], side["language"]),
                      chapters = words::amount("manga/chapters", side["chapters"]);
    return side["last"].is_number() ? brls::getStr("moving/facts", source, chapters, fmt::format("{:g}", side["last"].get<double>()))
                                    : brls::getStr("moving/facts_unnumbered", source, chapters);
}

// Closes the screens above the one it began on, one after the other.
static void goBack(const brls::Activity* until)
{
    const auto open = brls::Application::getActivitiesStack();
    if (open.size() > 1 && open.back() != until)
        brls::Application::popActivity(brls::TransitionAnimation::NONE, [until] { goBack(until); });
}

static void move(core::Requests& requests, const Plans& plan, int64_t to, bool both, bool downloads)
{
    const Json request = { { "request", "move" }, { "from", plan->from }, { "to", to }, { "both", both }, { "downloads", downloads } };
    requests.send(request, [plan, to, both](const Json& event) {
        if (failed(event))
            return complain(event);
        popups::message(both ? "moving/both_kept"_i18n : "moving/moved"_i18n);
        images::coverChanged(to);
        plan->moved(to);
        // Later: this answer belongs to one of the screens that close.
        brls::sync([until = plan->until] { goBack(until); });
    });
}

void choose(core::Requests& requests, const Plans& plan, int64_t to)
{
    if (std::exchange(plan->busy, true))
        return;
    // Only when it takes a while.
    brls::delay(1000, [plan] {
        if (plan->busy)
            popups::message("moving/comparing"_i18n);
    });
    requests.send({ { "request", "compare" }, { "from", plan->from }, { "to", to } }, [&requests, plan, to](const Json& event) {
        plan->busy = false;
        brls::NotificationManager::withdraw("moving/comparing"_i18n);
        if (failed(event))
            return complain(event);
        const Json &from = event["from"], &there = event["to"];
        std::string question = brls::getStr("moving/question", there["title"].get<std::string>(), facts(from), facts(there));
        if (event["read"] != 0)
            question += "\n\n" + words::amount("moving/read", event["read"]);
        if (event["lost"] != 0)
            question += "\n\n" + words::amount("moving/lost", event["lost"]);
        const int64_t downloads = from["downloads"];
        popups::ask(question,
            { { "moving/keep_both"_i18n, [&requests, plan, to] { move(requests, plan, to, true, false); } },
                { "moving/move"_i18n, [&requests, plan, to, downloads] {
                     if (downloads == 0)
                         return move(requests, plan, to, false, false);
                     const auto then = [&requests, plan, to](bool remove) { return [&requests, plan, to, remove] { move(requests, plan, to, false, remove); }; };
                     popups::ask(words::amount("moving/downloads_question", downloads),
                         { { "manga/keep_downloads"_i18n, then(false) }, { "manga/delete_downloads"_i18n, then(true) } });
                 } } });
    });
}

} // namespace moving
