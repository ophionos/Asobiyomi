#pragma once

namespace snx::net {

// Who is waiting, most urgent first. Within one priority, first come first served.
enum class Priority {
    Interactive = 0,  // something the user is looking at right now
    Reader = 1,       // the reader page on screen
    Prefetch = 2,     // what the user will probably need soon
};

}  // namespace snx::net
