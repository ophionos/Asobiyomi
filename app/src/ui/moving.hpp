// Moving a manga of the library to another source: comparing the two, asking, and going back to where it began.
#pragma once

#include <borealis.hpp>
#include <functional>
#include <memory>

#include "../core.hpp"

namespace moving
{

// What a search does when its results are for this, and not for reading.
struct Plan
{
    int64_t from;
    // The screen it began on. Those above it close when it is done.
    brls::Activity* until;
    // Runs before they close, with the new manga.
    std::function<void(int64_t)> moved;
    bool busy = false; // a source was asked already
};
using Plans = std::shared_ptr<Plan>; // none: an ordinary search

// The user chose the manga `to`.
void choose(core::Requests& requests, const Plans& plan, int64_t to);

} // namespace moving
