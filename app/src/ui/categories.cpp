#include "categories.hpp"

#include <borealis.hpp>

#include "../screens/screen.hpp"

using namespace brls::literals;

namespace categories
{

void choose(core::Requests& requests, const std::vector<int64_t>& manga, const std::string& yes,
    std::function<void(const Json& add, const Json& remove)> done, std::function<void()> none)
{
    requests.send({ { "request", "categories" }, { "manga", manga } }, [count = manga.size(), yes, done, none](const Json& event) {
        if (failed(event))
            return complain(event);
        if (event["categories"].empty())
            return none();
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
    });
}

} // namespace categories
