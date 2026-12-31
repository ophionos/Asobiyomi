#pragma once

#include <string>
#include <vector>

// Which translation fits, and which form of a word an amount takes. No window needed: tested by tools/test-cpp.sh.
namespace text
{

// The one of `there` for someone who wants `wanted`: the same, or one of the same family, "fr" for "fr-CA". "en-US" if there is none.
std::string bestLanguage(const std::string& wanted, const std::vector<std::string>& there);

// "zero", "one", "two", "few", "many" or "other", by Unicode's plural rules for whole numbers. A language that isn't here has "one" for 1.
// The same table is in tools/check-labels.py.
std::string pluralForm(const std::string& language, long long count);

} // namespace text
