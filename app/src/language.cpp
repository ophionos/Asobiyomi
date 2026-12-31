#include "language.hpp"

#include <borealis.hpp>
#include <cstdlib>
#include <filesystem>
#include <fstream>

#include "Languages.hpp"
#include "core.hpp"

#ifdef __SWITCH__
#include <switch.h>
#endif

namespace language
{

static core::Json read(const std::string& path)
{
    std::ifstream file(path);
    core::Json all = core::Json::parse(file, nullptr, false);
    return all.is_object() ? all : core::Json::object();
}

std::string console()
{
#ifdef __SWITCH__
    // Eight letters at most, not always with a zero behind them.
    char code[9] = {};
    u64 packed   = 0;
    if (R_FAILED(setGetSystemLanguage(&packed)))
        return brls::LOCALE_DEFAULT;
    std::memcpy(code, &packed, sizeof(packed));
    return code;
#else
    const char* chosen = std::getenv("BOREALIS_LANG");
    return chosen ? chosen : brls::LOCALE_DEFAULT;
#endif
}

std::vector<std::string> all()
{
    std::vector<std::string> found;
    std::error_code error;
    for (const auto& entry : std::filesystem::directory_iterator(BRLS_ASSET("i18n"), error))
        if (entry.is_directory(error))
            found.push_back(entry.path().filename().string());
    return found;
}

std::string nameOf(const std::string& language)
{
    return read(BRLS_ASSET("i18n/") + language + "/app.json").value("language", language);
}

void choose(const std::string& dataFolder)
{
    const core::Json saved  = read(dataFolder + "/settings.json");
    const auto values       = saved.find("values");
    std::string wanted;
    if (values != saved.end() && values->is_object())
        if (const auto own = values->find("app_language"); own != values->end() && own->is_string())
            wanted = own->get<std::string>();
    const std::string from = wanted.empty() ? console() : wanted;
    const std::string best = text::bestLanguage(from, all());
    brls::Platform::APP_LOCALE_DEFAULT = best;
    core::log(fmt::format("language: {} for {}{}", best, from, wanted.empty() ? "" : ", chosen by the user"));
}

} // namespace language
