// Putting a manga into the library, and taking it out: the same questions wherever it is done.
#pragma once

#include <functional>

#include "../core.hpp"

namespace keeping
{

// `manga` is the answer to the request `manga`, whose own `id` is the request's number. `done` runs once it is changed, with whether it is in the library now.
void turn(core::Requests& requests, int64_t id, const core::Json& manga, std::function<void(bool)> done);
// The same without that answer.
void turn(core::Requests& requests, int64_t id, std::function<void(bool)> done);

} // namespace keeping
