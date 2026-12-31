#include "Languages.hpp"

#include <algorithm>
#include <map>

namespace text
{

static std::string familyOf(const std::string& language)
{
    return language.substr(0, language.find_first_of("-_"));
}

std::string bestLanguage(const std::string& wanted, const std::vector<std::string>& there)
{
    // Older names, and how Chinese is written where.
    static const std::map<std::string, std::string> SAME = {
        { "zh-CN", "zh-Hans" }, { "zh", "zh-Hans" }, { "zh-SG", "zh-Hans" }, { "zh-TW", "zh-Hant" }, { "zh-HK", "zh-Hant" }, { "iw", "he" }, { "in", "id" }
    };
    const auto has     = [&](const std::string& name) { return std::find(there.begin(), there.end(), name) != there.end(); };
    const auto renamed = SAME.find(wanted);
    const std::string language = renamed == SAME.end() ? wanted : renamed->second, family = familyOf(language);
    if (has(language))
        return language;
    // The two kinds of Chinese are not for each other's readers.
    if (family != "zh" && family != "en")
    {
        if (has(family))
            return family;
        for (const std::string& other : there)
            if (familyOf(other) == family)
                return other;
    }
    return "en-US";
}

std::string pluralForm(const std::string& language, long long count)
{
    const std::string family = familyOf(language);
    const auto is            = [&family](std::initializer_list<const char*> names) {
        return std::any_of(names.begin(), names.end(), [&family](const char* name) { return family == name; });
    };
    const long long n = count < 0 ? -count : count, ten = n % 10, hundred = n % 100;
    const bool few = ten >= 2 && ten <= 4 && (hundred < 12 || hundred > 14);
    if (is({ "ja", "zh", "ko", "th", "vi", "id", "ms" }))
        return "other";
    if (is({ "fr", "hi", "bn", "fa" }) || language == "pt-BR" || language == "pt")
        return n <= 1 ? "one" : "other";
    if (is({ "ru", "uk", "be" }))
        return ten == 1 && hundred != 11 ? "one" : few ? "few" : "many";
    if (family == "pl")
        return n == 1 ? "one" : few ? "few" : "many";
    if (is({ "cs", "sk" }))
        return n == 1 ? "one" : n >= 2 && n <= 4 ? "few" : "other";
    if (is({ "sr", "hr", "bs" }))
        return ten == 1 && hundred != 11 ? "one" : few ? "few" : "other";
    if (family == "ro")
        return n == 1 ? "one" : n == 0 || (hundred >= 1 && hundred <= 19) ? "few" : "other";
    if (family == "ar")
        return n == 0 ? "zero" : n == 1 ? "one" : n == 2 ? "two" : hundred >= 3 && hundred <= 10 ? "few" : hundred >= 11 ? "many" : "other";
    if (family == "he")
        return n == 1 ? "one" : n == 2 ? "two" : "other";
    return n == 1 ? "one" : "other";
}

} // namespace text
