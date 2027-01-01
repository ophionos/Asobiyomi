#include "day_picker.hpp"

#include <borealis.hpp>
#include <cstdio>
#include <ctime>

#include "popups.hpp"
#include "words.hpp"

using namespace brls::literals;

namespace day_picker
{

struct Day
{
    int year = 0, month = 0, day = 0;

    std::string text() const { return fmt::format("{:04}-{:02}-{:02}", year, month, day); }
};

static Day read(const std::string& text)
{
    Day day;
    return std::sscanf(text.c_str(), "%d-%d-%d", &day.year, &day.month, &day.day) == 3 ? day : Day {};
}

// Noon, so that no change of the clocks leads to another day. mktime also repairs "the day before the first".
static std::tm noon(const Day& day, int further = 0)
{
    std::tm time {};
    time.tm_year  = day.year - 1900;
    time.tm_mon   = day.month - 1;
    time.tm_mday  = day.day + further;
    time.tm_hour  = 12;
    time.tm_isdst = -1;
    std::mktime(&time);
    return time;
}

static Day from(const std::tm& time)
{
    return { time.tm_year + 1900, time.tm_mon + 1, time.tm_mday };
}

static Day today()
{
    const std::time_t now = std::time(nullptr);
    std::tm here {};
    localtime_r(&now, &here);
    return from(here);
}

std::string shown(const std::string& day)
{
    std::tm time = noon(read(day));
    return words::date(static_cast<int64_t>(std::mktime(&time)) * 1000);
}

// How many days a month has: the day before the next one.
static int length(int year, int month)
{
    return from(noon({ year, month + 1, 1 }, -1)).day;
}

static void askDay(const std::string& title, Day now, int year, int month, std::function<void(std::string)> chosen)
{
    const Day last = today();
    const int end  = year == last.year && month == last.month ? last.day : length(year, month);
    std::vector<std::string> days;
    for (int i = 1; i <= end; i++)
        days.push_back(std::to_string(i));
    popups::choose(title, days, std::min(std::max(now.day, 1), end) - 1, [year, month, chosen](int which) { chosen(Day { year, month, which + 1 }.text()); });
}

static void askMonth(const std::string& title, Day now, int year, std::function<void(std::string)> chosen)
{
    const Day last = today();
    const int end  = year == last.year ? last.month : 12;
    std::vector<std::string> months;
    for (int i = 1; i <= end; i++)
        months.push_back(brls::getStr("dates/months/" + std::to_string(i)));
    popups::choose(title, months, std::min(std::max(now.month, 1), end) - 1,
        [title, now, year, chosen](int which) { askDay(title, now, year, which + 1, chosen); });
}

static void askYear(const std::string& title, Day now, std::function<void(std::string)> chosen)
{
    constexpr int EARLIEST = 1980;
    const int last         = std::max(today().year, EARLIEST);
    std::vector<std::string> years;
    for (int i = last; i >= EARLIEST; i--)
        years.push_back(std::to_string(i));
    popups::choose(title, years, last - std::min(std::max(now.year, EARLIEST), last),
        [title, now, last, chosen](int which) { askMonth(title, now, last - which, chosen); });
}

void ask(const std::string& title, const std::string& now, bool removable, std::function<void(std::string)> chosen)
{
    std::vector<popups::Choice> choices = {
        { "dates/today"_i18n, [chosen] { chosen(today().text()); } },
        { "dates/yesterday"_i18n, [chosen] { chosen(from(noon(today(), -1)).text()); } },
        { "dates/other"_i18n, [title, start = now.empty() ? today() : read(now), chosen] { askYear(title, start, chosen); } },
    };
    if (removable && !now.empty())
        choices.push_back({ "dates/none"_i18n, [chosen] { chosen(""); } });
    popups::menu(title, choices);
}

} // namespace day_picker
