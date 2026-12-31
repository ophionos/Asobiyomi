#include "words.hpp"

#include <chrono>
#include <ctime>

#include "../settings.hpp"

using namespace brls::literals;

namespace words
{

// borealis gives back the key itself when there is no label.
std::string find(const std::string& key)
{
    const std::string label = brls::internal::getRawStr(key);
    return label == key ? "" : label;
}

// Which form an amount takes in the language on screen, by Unicode's plural rules. Languages that aren't here use "one" for 1.
static std::string form(long long n)
{
    const std::string language = brls::Application::getLocale().substr(0, 2);
    const long long ten = n % 10, hundred = n % 100;
    if (language == "ja" || language == "zh" || language == "ko")
        return "other";
    if (language == "fr")
        return n <= 1 ? "one" : "other";
    if (language == "ru")
    {
        if (ten == 1 && hundred != 11)
            return "one";
        return ten >= 2 && ten <= 4 && (hundred < 12 || hundred > 14) ? "few" : "many";
    }
    return n == 1 ? "one" : "other";
}

std::string amount(const std::string& key, long long count)
{
    std::string name = key + "/" + form(count);
    if (find(name).empty())
        name = key + "/other";
    return brls::getStr(name, count);
}

Problem problem(const core::Json& event)
{
    const std::string code = event.value("error", "");
    const std::string detail = event.value("detail", "");
    if (code == "http")
        return { brls::getStr("errors/http", detail), "" };
    std::string title = find("errors/" + code);
    if (title.empty())
        title = brls::getStr("errors/unknown", code);
    return { title, detail };
}

static std::tm local(int64_t ms)
{
    const std::time_t seconds = ms / 1000;
    std::tm time {};
    localtime_r(&seconds, &time);
    return time;
}

static std::string format(const std::tm& time, const std::string& pattern)
{
    char text[64];
    return std::strftime(text, sizeof(text), pattern.c_str(), &time) > 0 ? text : "";
}

std::string date(int64_t ms)
{
    return ms <= 0 ? "" : date(ms, settings::get("date_format", 0));
}

std::string date(int64_t ms, int form)
{
    // The first is the language's own. The month's name is ours: strftime knows only English ones.
    static const std::vector<std::string> FORMS = { "", "%Y-%m-%d", "%d/%m/%Y", "%m/%d/%Y", "%d.%m.%Y", "%d MONTH %Y", "MONTH %d, %Y" };
    const std::tm time  = local(ms);
    std::string pattern = form > 0 && form < static_cast<int>(FORMS.size()) ? FORMS[form] : "dates/date"_i18n;
    if (const size_t at = pattern.find("MONTH"); at != std::string::npos)
        pattern.replace(at, 5, brls::getStr("dates/months/" + std::to_string(time.tm_mon + 1)));
    return format(time, pattern);
}

std::string time(int64_t ms)
{
    return format(local(ms), "dates/time"_i18n);
}

int64_t dayNumber(int64_t ms)
{
    std::tm time = local(ms);
    // Noon, so that summer time can't move it to another day.
    time.tm_hour = 12;
    time.tm_min = time.tm_sec = 0;
    return std::mktime(&time) / 86400;
}

std::string day(int64_t ms)
{
    if (!settings::get("dates_by_name", true).get<bool>())
        return date(ms);
    const auto now = std::chrono::system_clock::now().time_since_epoch();
    const int64_t ago = dayNumber(std::chrono::duration_cast<std::chrono::milliseconds>(now).count()) - dayNumber(ms);
    return ago == 0 ? "dates/today"_i18n : ago == 1 ? "dates/yesterday"_i18n : ago == -1 ? "dates/tomorrow"_i18n : date(ms);
}

// From Material Icons, which borealis brings.
const char* const BOOKMARK = "\uE866";

std::string downloadMark(const std::string& state)
{
    if (state == "there")
        return "\uE2C4"; // an arrow onto a line
    if (state == "waiting")
        return "\uE8B5"; // a clock
    return state == "failed" ? "\uE001" : "";
}

std::string size(uint64_t bytes)
{
    const uint64_t megabytes = (bytes + (1 << 19)) >> 20;
    if (megabytes < 1000)
        return brls::getStr("dates/megabytes", megabytes);
    const uint64_t tenths = (megabytes + 50) / 100;
    return brls::getStr("dates/gigabytes", tenths % 10 == 0 ? std::to_string(tenths / 10) : fmt::format("{:.1f}", tenths / 10.0));
}

std::string language(const std::string& code)
{
    std::string name = find("languages/" + code);
    if (name.empty())
        name = find("languages/" + code.substr(0, code.find_first_of("-_")));
    return name.empty() ? code : name;
}

std::string source(const std::string& name)
{
    return name.empty() ? "source/local"_i18n : name;
}

std::string source(const std::string& name, const std::string& language)
{
    return name.empty() ? source(name) : brls::getStr("extensions/source", name, words::language(language));
}

bool isEmpty(const core::Json& source)
{
    return source.value("local", false) && source.value("empty", false);
}

core::Json sources(const core::Json& event)
{
    core::Json all = event["sources"];
    for (core::Json& one : all)
        one["name"] = source(one["name"]);
    return all;
}

} // namespace words
