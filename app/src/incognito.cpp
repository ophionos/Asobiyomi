#include "incognito.hpp"

#include "core.hpp"

namespace incognito
{

static bool now = false;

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

std::string named(const std::string& name)
{
    return now ? "(incognito)" : name;
}

} // namespace incognito
