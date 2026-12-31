#include "keeping.hpp"

#include <borealis.hpp>

#include "../screens/screen.hpp"
#include "categories.hpp"

using namespace brls::literals;

namespace keeping
{

void turn(core::Requests& requests, int64_t id, const Json& manga, std::function<void(bool)> done)
{
    const bool on     = !manga["favorite"].get<bool>();
    const auto change = [&requests, id, on, done](bool downloads) {
        requests.send({ { "request", "favorite" }, { "manga", id }, { "on", on }, { "downloads", downloads } }, [on, done](const Json& event) {
            if (failed(event))
                return complain(event);
            popups::message(on ? "manga/kept"_i18n : "manga/dropped"_i18n);
            done(on);
        });
    };
    const auto add = [&requests, id, change] {
        categories::chooseForNew(requests, id, [&requests, id, change](const Json& into, const Json& out) {
            if (into.empty() && out.empty())
                return change(false);
            requests.send({ { "request", "categorize" }, { "manga", { id } }, { "add", into }, { "remove", out } }, [change](const Json& event) {
                failed(event) ? complain(event) : change(false);
            });
        });
    };
    std::string others;
    for (const Json& name : manga["others"])
        others += (others.empty() ? "" : ", ") + name.get<std::string>();
    if (on && !others.empty())
        popups::ask(brls::getStr("manga/known_question", others), "manga/keep"_i18n, add);
    else if (on)
        add();
    else if (manga.value("downloads", 0) != 0)
        popups::ask(words::amount("manga/drop_downloads_question", manga["downloads"]),
            { { "manga/keep_downloads"_i18n, [change] { change(false); } }, { "manga/delete_downloads"_i18n, [change] { change(true); } } });
    else
        popups::ask("manga/drop_question"_i18n, "manga/drop"_i18n, [change] { change(false); });
}

void turn(core::Requests& requests, int64_t id, std::function<void(bool)> done)
{
    // In parts: its chapters are of no interest here, and there may be thousands.
    requests.send({ { "request", "manga" }, { "id", id }, { "parts", true } }, [&requests, id, done](const Json& event) {
        if (failed(event))
            return complain(event);
        if (event.value("event", "") != "part")
            turn(requests, id, event, done);
    });
}

} // namespace keeping
