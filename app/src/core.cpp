#include "core.hpp"

#include <algorithm>
#include <chrono>
#include <cstring>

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
// Milliseconds of a frame for answers.
static constexpr double BUDGET = 6;
static std::vector<News*> listeners;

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
    listeners.clear();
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

News::News(std::string event, Handler handler)
    : event(std::move(event))
    , handler(std::move(handler))
{
    listeners.push_back(this);
}

News::~News()
{
    listeners.erase(std::remove(listeners.begin(), listeners.end(), this), listeners.end());
}

std::string& data()
{
    return eventData;
}

void poll()
{
    using Clock = std::chrono::steady_clock;
    const auto since = [](Clock::time_point start) { return std::chrono::duration<double, std::milli>(Clock::now() - start).count(); };
    // A long answer comes in parts. Some of them wait for the next frame, so that the interface doesn't.
    const auto frame = Clock::now();
    while (char* text = since(frame) < BUDGET ? asobi_next_event() : nullptr)
    {
        const auto start  = Clock::now();
        const size_t size = std::strlen(text);
        const Json event = Json::parse(text, nullptr, false);
        asobi_free_event(text);
        if (!event.is_object())
            continue;

        const uint64_t id = event.value("id", uint64_t(0));
        if (id == 0)
        {
            const std::string name = event.value("event", "");
            // A copy: one of them may close a screen, and others with it.
            for (News* one : std::vector<News*>(listeners))
                if (std::find(listeners.begin(), listeners.end(), one) != listeners.end() && one->event == name)
                {
                    const Handler handler = one->handler;
                    handler(event);
                }
            continue;
        }
        // Taken even when nobody waits for it, so that it is freed.
        eventData.clear();
        const size_t length = event.value("bytes", size_t(0));
        if (uint8_t* bytes = length > 0 ? asobi_take_bytes(id) : nullptr)
        {
            eventData.assign(reinterpret_cast<const char*>(bytes), length);
            asobi_free_bytes(bytes, length);
        }
        auto found = waiting.find(id);
        if (found == waiting.end())
            continue;
        // A copy: the handler may close its screen, which removes it from the map.
        Handler handler = found->second.handler;
        // Every request ends with one event that is neither "line", "part" nor "progress".
        const std::string kind = event.value("event", "");
        if (kind != "line" && kind != "part" && kind != "progress")
        {
            found->second.owner->ids.erase(id);
            waiting.erase(found);
        }
        // What goes wrong on one screen must not end the app.
        try
        {
            const double read = since(start);
            letters::check(event);
            const double checked = since(start);
            handler(event);
            // More than a frame.
            if (const double all = since(start); all > 16)
                log(fmt::format("steps of an answer of {} KB on the screen: read {:.0f} ms, letters {:.0f} ms, shown {:.0f} ms", size / 1024,
                    read, checked - read, all - checked));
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
