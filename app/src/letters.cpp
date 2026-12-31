#include "letters.hpp"

#include "Shaping.hpp"

#include <nanovg.h>

#include <borealis.hpp>
#include <fstream>
#include <unordered_set>

#ifdef __SWITCH__
#include <switch.h>
#endif

#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
#define STBTT_STATIC
#define STB_TRUETYPE_IMPLEMENTATION
#include <borealis/extern/nanovg/stb_truetype.h>
#pragma GCC diagnostic pop

namespace letters
{

static std::vector<stbtt_fontinfo> fonts;

static void know(const void* data)
{
    stbtt_fontinfo font;
    const auto* bytes = static_cast<const unsigned char*>(data);
    if (stbtt_InitFont(&font, bytes, stbtt_GetFontOffsetForIndex(bytes, 0)))
        fonts.push_back(font);
}

// The file stays in memory for as long as the app runs: both borealis and we read from it.
static std::string* fileOf(const std::string& name)
{
    std::ifstream file(BRLS_ASSET("font/") + name, std::ios::binary);
    auto* data = new std::string(std::istreambuf_iterator<char>(file), {});
    if (!data->empty())
        know(data->data());
    return data;
}

static void add(const std::string& name)
{
    std::string* data = fileOf(name);
    if (!data->empty() && brls::Application::loadFontFromMemory(name, data->data(), data->size(), false))
        nvgAddFallbackFontId(brls::Application::getNVGContext(), brls::Application::getFont(brls::FONT_REGULAR),
            brls::Application::getFont(name));
    else
        core::log("FAILED font: " + name);
}

// Fonts of scripts whose letters join are no fallbacks: drawn letter by letter, they would be no words.
static text::ScriptFont scriptFont(const std::string& script)
{
    const std::string name  = "scripts/" + script + ".ttf";
    const std::string* data = fileOf(name);
    if (data->empty() || !brls::Application::loadFontFromMemory(name, const_cast<char*>(data->data()), data->size(), false))
    {
        core::log("FAILED font: " + name);
        return {};
    }
    return { data->data(), data->size(), brls::Application::getFont(name) };
}

static int shapeForNanovg(const char* text, const char* end, int drawn, int fromRight, const ShapedPiece** pieces)
{
    const std::vector<ShapedPiece>& found = text::shape(text, end ? end : text + strlen(text), drawn != 0, fromRight);
    *pieces                               = found.data();
    return int(found.size());
}

static int directionForNanovg(const char* text, const char* end)
{
    return text::runsFromRight(text, end ? end : text + strlen(text));
}

#ifdef __SWITCH__
static bool consoleHas(PlSharedFontType type)
{
    PlFontData font;
    return R_SUCCEEDED(plGetSharedFontByType(&font, type)) && font.size > 0;
}
#endif

void chooseFont()
{
#ifdef __SWITCH__
    if (consoleHas(PlSharedFontType_Standard))
        return;
    // An emulator without the console's firmware.
    const u32 v = hosversionGet();
    core::log(fmt::format("no fonts from system {}.{}.{}: using our own", HOSVER_MAJOR(v), HOSVER_MINOR(v), HOSVER_MICRO(v)));
#endif
    brls::FontLoader::USER_FONT_PATH = BRLS_ASSET("font/NotoSans-Regular.ttf");
    brls::FontLoader::USER_ICON_PATH = BRLS_ASSET("font/buttons.ttf");
}

void addFonts()
{
#ifdef __SWITCH__
    NVGcontext* vg = brls::Application::getNVGContext();
    const int text = brls::Application::getFont(brls::FONT_REGULAR);
    if (!consoleHas(PlSharedFontType_NintendoExt))
    {
        // Before borealis's icons, which use the same numbers for other pictures.
        nvgResetFallbackFontsId(vg, text);
        add("buttons.ttf");
        nvgAddFallbackFontId(vg, text, brls::Application::getFont(brls::FONT_MATERIAL_ICONS));
    }
    for (int type = 0; type < PlSharedFontType_Total; ++type)
    {
        PlFontData font;
        if (R_SUCCEEDED(plGetSharedFontByType(&font, PlSharedFontType(type))) && font.size > 0)
            know(font.address);
    }
    // borealis hangs it on the other Chinese font, where nothing looks for it.
    if (consoleHas(PlSharedFontType_ExtChineseSimplified))
        nvgAddFallbackFontId(vg, text, brls::Application::getFont(brls::FONT_CHINESE_SIMPLIFIED_EXT));
#endif
    if (brls::FontLoader::USER_FONT_PATH == BRLS_ASSET("font/NotoSans-Regular.ttf"))
        fileOf("NotoSans-Regular.ttf");
    else
        add("NotoSans-Regular.ttf");
    add("more.ttf");
    text::useFonts(scriptFont);
    textShaper = { shapeForNanovg, directionForNanovg };
}

static void check(const std::string& text)
{
    static std::unordered_set<uint32_t> seen;
    for (size_t i = 0; i < text.size();)
    {
        const auto first = static_cast<unsigned char>(text[i++]);
        if (first < 0x80)
            continue;
        uint32_t letter = first >= 0xF0 ? first & 0x07 : first >= 0xE0 ? first & 0x0F : first & 0x1F;
        for (; i < text.size() && (text[i] & 0xC0) == 0x80; ++i)
            letter = letter << 6 | (text[i] & 0x3F);
        if (seen.size() >= 20000 || !seen.insert(letter).second)
            continue;
        const bool found = text::has(letter) || std::any_of(fonts.begin(), fonts.end(),
            [letter](const stbtt_fontinfo& font) { return stbtt_FindGlyphIndex(&font, int(letter)) != 0; });
        static int told = 0;
        if (!found && told++ < 200)
            core::log(fmt::format("no letter for U+{:04X}", letter));
    }
}

void check(const core::Json& answer)
{
    if (answer.is_string())
        check(answer.get_ref<const std::string&>());
    else if (answer.is_structured())
        for (const core::Json& part : answer)
            check(part);
}

} // namespace letters
