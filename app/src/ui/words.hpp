// Facts from the core, as words. The words themselves are in resources/i18n (docs/specs/languages.md).
#pragma once

#include <borealis.hpp>
#include <string>

#include "../core.hpp"

namespace words
{

// A label that depends on an amount: `key` holds one label for each form ("one", "other", ...).
std::string amount(const std::string& key, long long count);

// The label, or an empty text when there is none.
std::string find(const std::string& key);

// What went wrong, from an "error" event: a sentence, and below it the words of the extension or site, if any.
struct Problem
{
    std::string title;
    std::string detail;
};
Problem problem(const core::Json& event);

// Milliseconds since 1970. An empty text for 0.
std::string date(int64_t ms);
// In one of the ways that the setting "date_format" chooses from.
constexpr int DATE_FORMS = 7;
std::string date(int64_t ms, int form);
// Today, yesterday, tomorrow, or the date. The user may want only the date.
std::string day(int64_t ms);
std::string time(int64_t ms);
// Which day it is, to compare.
int64_t dayNumber(int64_t ms);

std::string size(uint64_t bytes);
// A small picture for a chapter that is on the card, or waits to be. `state` is the core's word for it, or empty.
std::string downloadMark(const std::string& state);
// The same for a chapter with a bookmark.
extern const char* const BOOKMARK;
// "English" for "en", and the code itself when we have no name for it.
std::string language(const std::string& code);

// A source's name. The core has none for the reader's own files.
std::string source(const std::string& name);
// With its language, if it has one.
std::string source(const std::string& name, const std::string& language);
// The sources of a "sources" event, each with a name.
core::Json sources(const core::Json& event);
// The reader's own files, and there are none: as good as no source.
bool isEmpty(const core::Json& source);

} // namespace words
