// The core, for screens: a request takes a function that gets its events.
#pragma once

#include <cstdint>
#include <functional>
#include <nlohmann/json.hpp>
#include <string>
#include <unordered_map>
#include <unordered_set>

namespace core
{

using Json    = nlohmann::json;
using Handler = std::function<void(const Json& event)>;

bool start(const std::string& dir);
void stop();
void log(const std::string& line);
// ", 120 MB in use", for the log. Empty on a PC.
std::string memory();

// Hands waiting events to their handlers. Call once a frame, on the interface's thread.
void poll();

// Hears an event that the core sends by itself, for as long as this exists.
class News
{
  public:
    News(std::string event, Handler handler);
    ~News();
    News(const News&)            = delete;
    News& operator=(const News&) = delete;

  private:
    friend void poll();
    std::string event;
    Handler handler;
};

// The data that came with the event being handled, such as an image's file. The handler may take it.
std::string& data();

// What one screen asks for. When the screen goes, its requests are cancelled and its handlers forgotten.
class Requests
{
  public:
    Requests() = default;
    ~Requests();
    Requests(const Requests&)            = delete;
    Requests& operator=(const Requests&) = delete;

    // Returns the request's number, or 0 when the core doesn't run.
    uint64_t send(const Json& request, Handler handler);
    // Harmless when it has ended.
    void cancel(uint64_t id);
    void cancelAll();

  private:
    friend void poll();
    std::unordered_set<uint64_t> ids;
};

// For what must be finished even when its screen goes: saving, installing. A handler can't rely on its screen (Screen::alive).
Requests& lasting();

} // namespace core
