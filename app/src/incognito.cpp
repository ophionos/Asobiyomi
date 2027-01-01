#include "incognito.hpp"

#include <set>

#include "core.hpp"

namespace incognito
{

static bool now = false;
static std::set<std::string> extensions;

static void hear(const core::Json& event)
{
    if (event.value("event", "") == "incognito")
        extensions = event["extensions"].get<std::set<std::string>>();
}

void load()
{
    core::lasting().send({ { "request", "incognito" } }, hear);
}

bool on()
{
    return now;
}

void set(bool on)
{
    now = on;
    core::lasting().send({ { "request", "incognito" }, { "on", on } }, [](const core::Json&) {});
    core::log(on ? "incognito: on" : "incognito: off");
}

bool of(const std::string& package)
{
    return extensions.count(package) != 0;
}

void set(const std::string& package, bool on)
{
    on ? void(extensions.insert(package)) : void(extensions.erase(package));
    core::lasting().send({ { "request", "incognito" }, { "package", package }, { "on", on } }, hear);
    core::log(on ? "incognito for an extension: on" : "incognito for an extension: off");
}

std::string named(const std::string& name)
{
    return now || !extensions.empty() ? "(incognito)" : name;
}

} // namespace incognito
