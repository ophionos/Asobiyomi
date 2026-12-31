#include "core.hpp"

#include "asobi_core.h"
#include "letters.hpp"
#include "script.hpp"

#ifdef __SWITCH__
extern "C" size_t asobi_heap_used(void); // switch/nx.c
#endif

namespace core
{

struct Waiting
{
    Requests* owner;
    Handler handler;
};
static std::unordered_map<uint64_t, Waiting> waiting;
static std::string eventData;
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
    waiting.clear();
    coreHandler = nullptr;
}

void log(const std::string& line)
{
    asobi_log(line.c_str());
    script::heard(line);
}

std::string memory()
{
#ifdef __SWITCH__
    return ", " + std::to_string(asobi_heap_used() >> 20) + " MB in use";
#else
    return "";
#endif
}

void onCoreEvent(Handler handler)
{
    coreHandler = std::move(handler);
}

std::string& data()
{
    return eventData;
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
        // Taken even when nobody waits for it, so that it is freed.
        eventData.clear();
        const size_t size = event.value("bytes", size_t(0));
        if (uint8_t* bytes = size > 0 ? asobi_take_bytes(id) : nullptr)
        {
            eventData.assign(reinterpret_cast<const char*>(bytes), size);
            asobi_free_bytes(bytes, size);
        }
        auto found = waiting.find(id);
        if (found == waiting.end())
            continue;
        // A copy: the handler may close its screen, which removes it from the map.
        Handler handler = found->second.handler;
        // Every request ends with one event that isn't "line".
        if (event.value("event", "") != "line")
        {
            found->second.owner->ids.erase(id);
            waiting.erase(found);
        }
        // What goes wrong on one screen must not end the app.
        try
        {
            letters::check(event);
            handler(event);
        }
        catch (const std::exception& e)
        {
            log(fmt::format("FAILED an answer could not be shown: {}: {}", e.what(), dump(event).substr(0, 300)));
        }
    }
    eventData = std::string();
}

uint64_t Requests::send(const Json& request, Handler handler)
{
    const uint64_t id = asobi_request(dump(request).c_str());
    if (id == 0)
        return 0;
    waiting[id] = { this, std::move(handler) };
    ids.insert(id);
    return id;
}

void Requests::cancel(uint64_t id)
{
    if (ids.erase(id) == 0)
        return;
    waiting.erase(id);
    asobi_cancel(id);
}

void Requests::cancelAll()
{
    if (!ids.empty())
        log(fmt::format("requests stopped: {}", ids.size()));
    for (uint64_t id : ids)
    {
        waiting.erase(id);
        asobi_cancel(id);
    }
    ids.clear();
}

Requests& lasting()
{
    // Never destroyed: the core stops first.
    static auto* requests = new Requests();
    return *requests;
}

Requests::~Requests()
{
    cancelAll();
}

} // namespace core
