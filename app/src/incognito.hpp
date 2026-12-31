// While it is on, the app doesn't remember what is read. The core keeps to it; this says it to the interface. It ends with the app.
#pragma once

#include <string>

namespace incognito
{

bool on();
void set(bool on);

// For the log: a name of something that was opened, or a word in its place while this is on.
std::string named(const std::string& name);

} // namespace incognito
