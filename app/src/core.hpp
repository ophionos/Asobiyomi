// The core, for screens: a request takes a function that gets its events.
#pragma once

#include <cstdint>
#include <functional>
#include <nlohmann/json.hpp>
#include <string>
#include <unordered_map>
#include <vector>

namespace core
{

using Json    = nlohmann::json;
using Handler = std::function<void(const Json& event)>;

bool start(const std::string& dir);
void stop();
void log(const std::string& line);

// Hands waiting events to their handlers. Call once a frame, on the interface's thread.
void poll();

// For the events that the core sends by itself.
void onCoreEvent(Handler handler);

// What one screen asks for. When the screen goes, its requests are cancelled and its handlers forgotten.
class Requests
{
  public:
    Requests() = default;
    ~Requests();
    Requests(const Requests&)            = delete;
    Requests& operator=(const Requests&) = delete;

    // False when the core doesn't run.
    bool send(const Json& request, Handler handler);

  private:
    std::vector<uint64_t> ids;
};

} // namespace core
