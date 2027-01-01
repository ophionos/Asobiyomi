// What is read leaves no trace: in the whole app until it closes, or always for what some extensions bring. The core keeps to it
// (crates/asobi-core/src/incognito.rs); this says it to the interface.
#pragma once

#include <string>

namespace incognito
{

// Asks the core for the extensions that always are. Once, before the first screen is made.
void load();

bool on();
void set(bool on);

// For one extension, by its package.
bool of(const std::string& package);
void set(const std::string& package, bool on);

// For the log: a name of something that was opened, or a word in its place. A menu or message doesn't know whose name it shows, so all are
// left out while the mode is on or any extension is incognito.
std::string named(const std::string& name);

} // namespace incognito
