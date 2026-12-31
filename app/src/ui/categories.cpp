#include "categories.hpp"

#include <borealis.hpp>

#include "../screens/screen.hpp"
#include "../settings.hpp"

using namespace brls::literals;

namespace categories
{

using Done = std::function<void(const Json& add, const Json& remove)>;

// `event`: the answer to the request `categories` for `count` manga.
static void ask(const Json& event, size_t count, const std::string& yes, Done done)
{
    std::vector<int64_t> ids;
    std::vector<std::string> names;
    std::vector<popups::Part> before;
    for (const Json& category : event["categories"])
    {
        ids.push_back(category["id"]);
        names.push_back(category["name"]);
        const size_t inside = category["chosen"];
        before.push_back(inside == 0 ? popups::Part::None : inside < count ? popups::Part::Some : popups::Part::All);
    }
    popups::chooseParts("categories/title"_i18n, names, before, yes, [ids, before, done](std::vector<popups::Part> now) {
        Json add = Json::array(), remove = Json::array();
        for (size_t i = 0; i < ids.size(); i++)
            if (now[i] != before[i])
                (now[i] == popups::Part::All ? add : remove).push_back(ids[i]);
        done(add, remove);
    });
}

void choose(core::Requests& requests, const std::vector<int64_t>& manga, const std::string& yes, Done done, std::function<void()> none)
{
    requests.send({ { "request", "categories" }, { "manga", manga } }, [count = manga.size(), yes, done, none](const Json& event) {
        if (failed(event))
            return complain(event);
        event["categories"].empty() ? none() : ask(event, count, yes, done);
    });
}

void chooseForNew(core::Requests& requests, int64_t manga, Done done)
{
    requests.send({ { "request", "categories" }, { "manga", { manga } } }, [done](const Json& event) {
        if (failed(event))
            return complain(event);
        const Json& all = event["categories"];
        if (all.empty())
            return done(Json::array(), Json::array());
        const int64_t wish = settings::get(FOR_NEW, ASK);
        Json add = Json::array(), others = Json::array();
        for (const Json& category : all)
            (category["id"] == wish ? add : others).push_back(category["id"]);
        // One that was deleted meanwhile: ask again.
        if (wish != NONE && add.empty())
            return ask(event, 1, "manga/keep"_i18n, done);
        // Only there, whatever it was in before.
        done(add, others);
    });
}

} // namespace categories
