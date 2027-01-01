#include "settings.hpp"

#include <algorithm>
#include <borealis.hpp>
#include <ctime>
#include <memory>

#include "language.hpp"

namespace settings
{

static core::Json values = core::Json::object();
static std::unique_ptr<core::Requests> requests;

// The core needs them too, and doesn't know the console's language.
static void keepLanguages()
{
    if (!values.contains("languages"))
        set("languages", languages());
}

// The same for the clock: the core counts in days.
static void keepClock()
{
    const std::time_t now = std::time(nullptr);
    std::tm here {}, utc {};
    localtime_r(&now, &here);
    gmtime_r(&now, &utc);
    const int days    = here.tm_year != utc.tm_year ? here.tm_year - utc.tm_year : here.tm_yday - utc.tm_yday;
    const int minutes = (days * 24 + here.tm_hour - utc.tm_hour) * 60 + here.tm_min - utc.tm_min;
    if (get("minutes_from_utc", 0) != minutes)
        set("minutes_from_utc", minutes);
}

void load(std::function<void()> ready)
{
    requests        = std::make_unique<core::Requests>();
    const bool sent = 0 != requests->send({ { "request", "settings" } }, [ready](const core::Json& event) {
        if (event.contains("settings") && event["settings"].is_object())
            values = event["settings"];
        keepLanguages();
        keepClock();
        ready();
    });
    if (!sent)
        ready();
}

void stop()
{
    requests.reset();
}

core::Json get(const std::string& key, const core::Json& otherwise)
{
    const auto found = values.find(key);
    // A value of another kind comes from a damaged file or another version.
    const auto same  = [&] { return found->type() == otherwise.type() || (found->is_number() && otherwise.is_number()); };
    return found != values.end() && same() ? *found : otherwise;
}

void set(const std::string& key, const core::Json& value)
{
    values[key] = value;
    requests->send({ { "request", "set" }, { "values", { { key, value } } } }, [](const core::Json& event) {
        if (event.value("event", "") == "error")
            core::log("settings: not saved, " + event.value("error", ""));
    });
}

void reset()
{
    values = core::Json::object();
    requests->send({ { "request", "reset_settings" } }, [](const core::Json&) {});
    keepLanguages();
    keepClock();
}

std::vector<std::string> languages()
{
    const core::Json saved = get("languages", core::Json::array());
    std::vector<std::string> all;
    for (const core::Json& code : saved)
        if (code.is_string())
            all.push_back(code);
    if (!all.empty())
        return all;
    const std::string own = language::console().substr(0, 2);
    return own == "en" ? std::vector<std::string> { "all", "en" } : std::vector<std::string> { "all", "en", own };
}

bool showsLanguage(const std::string& code)
{
    const std::string base = code.substr(0, code.find_first_of("-_"));
    for (const std::string& language : languages())
        if (language == code || language == base)
            return true;
    return false;
}

bool downloadedOnly()
{
    return get("downloaded_only", false);
}

snx::core::ReaderSettings reader()
{
    using namespace snx::core;
    const auto one = [](const char* key, int otherwise, int last) {
        const int value = get(key, otherwise).get<int>();
        return value >= 0 && value <= last ? value : otherwise;
    };
    ReaderSettings r;
    const int mode   = one("reader_direction", 1, 3);
    r.direction      = static_cast<ReadingDirection>(std::min(mode, 2));
    r.gaps           = mode == 3;
    r.fit            = static_cast<PageFit>(one("reader_fit", 0, 3));
    r.background     = static_cast<ReaderBackground>(one("reader_background", 0, 2));
    r.showPageNumber = get("reader_page_number", true).get<bool>();
    r.orientation    = static_cast<ReaderOrientation>(one("reader_orientation", 0, 2));
    r.lastPortrait   = static_cast<ReaderOrientation>(one("reader_last_portrait", 1, 2));
    r.zoomOnTurn     = static_cast<ZoomOnTurn>(one("reader_zoom_on_turn", 0, 1));
    r.splitSpreads   = static_cast<SpreadSplit>(one("reader_split", 0, 5));
    r.start          = static_cast<PageStart>(one("reader_start", 0, 3));
    r.stripWidth     = static_cast<StripWidth>(one("reader_strip_width", 0, 2));
    r.twoPages       = get("reader_two_pages", false).get<bool>();
    r.between        = get("reader_between", true).get<bool>();
    r.crop           = get("reader_crop", false).get<bool>();
    r.stripCrop      = get("reader_strip_crop", false).get<bool>();
    r.dim            = one("reader_dim", 0, 90);
    r.tint           = one("reader_tint", 0, 4);
    r.tintStrength   = one("reader_tint_strength", 50, 100);
    r.gray           = get("reader_gray", false).get<bool>();
    r.inverted       = get("reader_inverted", false).get<bool>();
    return r;
}

} // namespace settings
