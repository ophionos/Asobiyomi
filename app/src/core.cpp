#include "core.hpp"

#include "asobi_core.h"

namespace core
{

static std::unordered_map<uint64_t, Handler> handlers;
static Handler coreHandler;

// No screen may crash on text that isn't UTF-8.
static std::string dump(const Json& json)
{
    return json.dump(-1, ' ', false, Json::error_handler_t::replace);
}

bool start(const std::string& dir)
{
#ifdef __SWITCH__
    asobi_switch_prepare();
#endif
    return asobi_start(dir.c_str()) != 0;
}

void stop()
{
    asobi_stop();
    handlers.clear();
    coreHandler = nullptr;
}

void log(const std::string& line)
{
    asobi_log(line.c_str());
}

void onCoreEvent(Handler handler)
{
    coreHandler = std::move(handler);
}

void poll()
{
    while (char* text = asobi_next_event())
    {
        const Json event = Json::parse(text, nullptr, false);
        asobi_free_event(text);
        if (!event.is_object())
            continue;

        const uint64_t id = event.value("id", uint64_t(0));
        if (id == 0)
        {
            if (coreHandler)
                coreHandler(event);
            continue;
        }
        auto found = handlers.find(id);
        if (found == handlers.end())
            continue;
        // A copy: the handler may close its screen, which removes it from the map.
        Handler handler = found->second;
        // Every request ends with one event that isn't "line".
        if (event.value("event", "") != "line")
            handlers.erase(found);
        handler(event);
    }
}

bool Requests::send(const Json& request, Handler handler)
{
    const uint64_t id = asobi_request(dump(request).c_str());
    if (id == 0)
        return false;
    handlers[id] = std::move(handler);
    ids.push_back(id);
    return true;
}

Requests::~Requests()
{
    for (uint64_t id : ids)
        if (handlers.erase(id))
            asobi_cancel(id);
}

} // namespace core
