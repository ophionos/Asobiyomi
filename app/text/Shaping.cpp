#include "Shaping.hpp"

#include <SheenBidi/SheenBidi.h>
#include <hb-ot.h>
#include <hb.h>

#include <algorithm>
#include <cstdint>
#include <cstring>
#include <memory>
#include <string_view>
#include <unordered_map>

namespace text
{

namespace
{

struct Script
{
    const char* name;
    hb_script_t script;
    // Its blocks of letters, the same as in tools/make-script-fonts.py.
    std::vector<std::pair<uint32_t, uint32_t>> blocks;
    bool asked       = false;
    std::shared_ptr<hb_font_t> font;
    float unitsPerEm = 1000;
    int id           = -1;
};

std::vector<Script>& scripts()
{
    static std::vector<Script> all = {
        { "Hebrew", HB_SCRIPT_HEBREW, { { 0x0590, 0x05FF }, { 0xFB1D, 0xFB4F } } },
        { "Arabic", HB_SCRIPT_ARABIC, { { 0x0600, 0x06FF }, { 0x0750, 0x077F }, { 0x0870, 0x08FF }, { 0xFB50, 0xFDFF }, { 0xFE70, 0xFEFC } } },
        { "Devanagari", HB_SCRIPT_DEVANAGARI, { { 0x0900, 0x097F }, { 0xA8E0, 0xA8FF } } },
        { "Bengali", HB_SCRIPT_BENGALI, { { 0x0980, 0x09FF } } },
        { "Gurmukhi", HB_SCRIPT_GURMUKHI, { { 0x0A00, 0x0A7F } } },
        { "Gujarati", HB_SCRIPT_GUJARATI, { { 0x0A80, 0x0AFF } } },
        { "Oriya", HB_SCRIPT_ORIYA, { { 0x0B00, 0x0B7F } } },
        { "Tamil", HB_SCRIPT_TAMIL, { { 0x0B80, 0x0BFF } } },
        { "Telugu", HB_SCRIPT_TELUGU, { { 0x0C00, 0x0C7F } } },
        { "Kannada", HB_SCRIPT_KANNADA, { { 0x0C80, 0x0CFF } } },
        { "Malayalam", HB_SCRIPT_MALAYALAM, { { 0x0D00, 0x0D7F } } },
        { "Sinhala", HB_SCRIPT_SINHALA, { { 0x0D80, 0x0DFF } } },
    };
    return all;
}

std::function<ScriptFont(const std::string&)> loadFont;

struct Letter
{
    uint32_t code, start, next;
    int script; // in scripts(), or -1
};

int scriptOf(uint32_t code)
{
    if (code < 0x0590 || (code > 0x0DFF && code < 0xA8E0) || code > 0xFEFC)
        return -1;
    const auto& all = scripts();
    for (std::size_t i = 0; i < all.size(); ++i)
        for (const auto& [first, last] : all[i].blocks)
            if (code >= first && code <= last)
                return int(i);
    return -1;
}

// With its font, or null if there is none.
Script* open(int script)
{
    if (script < 0)
        return nullptr;
    Script& found = scripts()[script];
    if (!found.asked)
    {
        found.asked = true;
        const ScriptFont font = loadFont ? loadFont(found.name) : ScriptFont {};
        if (font.data && font.id >= 0)
        {
            hb_blob_t* blob = hb_blob_create(static_cast<const char*>(font.data), unsigned(font.size), HB_MEMORY_MODE_READONLY, nullptr, nullptr);
            hb_face_t* face = hb_face_create(blob, 0);
            found.font.reset(hb_font_create(face), hb_font_destroy);
            found.unitsPerEm = float(hb_face_get_upem(face));
            found.id         = font.id;
            hb_face_destroy(face);
            hb_blob_destroy(blob);
        }
    }
    return found.font ? &found : nullptr;
}

bool hasLetter(int script, uint32_t code)
{
    hb_codepoint_t shape;
    const Script* found = open(script);
    return found && hb_font_get_nominal_glyph(found->font.get(), code, &shape);
}

// Texts that need this start a letter with one of these bytes: a quick look, as nearly all texts have none.
bool worthALook(const char* text, const char* end)
{
    return std::any_of(text, end, [](char c)
        {
        const auto byte = static_cast<unsigned char>(c);
        return (byte >= 0xD6 && byte <= 0xE0) || byte == 0xE2 || byte == 0xEA || byte == 0xEF; });
}

// Signs that choose a direction and show nothing.
bool turns(uint32_t code)
{
    return code == 0x200E || code == 0x200F || (code >= 0x202A && code <= 0x202E) || (code >= 0x2066 && code <= 0x2069);
}

// Letter by letter, and which font each needs. False if the text needs none of this.
bool read(std::string_view text, std::vector<Letter>& letters)
{
    bool needed = false;
    int script  = -1;
    SBUInteger at = 0;
    while (at < text.size())
    {
        const auto start    = uint32_t(at);
        const uint32_t code = SBCodepointDecodeNextFromUTF8(reinterpret_cast<const SBUInt8*>(text.data()), text.size(), &at);
        // What several scripts share stays with the letter before it, if its font has it: full stops, and the signs that join and part.
        const bool shared = code == 0x0964 || code == 0x0965 || code == 0x200C || code == 0x200D || code == 0x25CC;
        if (!shared || !hasLetter(script, code))
            script = scriptOf(code);
        needed = needed || script >= 0 || turns(code);
        letters.push_back({ code, start, uint32_t(at), script });
    }
    return needed;
}

using Pieces = std::vector<ShapedPiece>;

// letters[first, last) are of one script and direction. `measured` has a piece for each letter of the text.
void shapeRun(std::string_view text, const std::vector<Letter>& letters, std::size_t first, std::size_t last, bool fromRight, Pieces* drawn, Pieces* measured)
{
    const Script* script = open(letters[first].script);
    if (!script)
    {
        for (std::size_t i = 0; i < last - first; ++i)
        {
            const Letter& letter = letters[fromRight ? last - 1 - i : first + i];
            // A bracket that opens on the left closes on the right.
            const uint32_t mirror = fromRight ? SBCodepointGetMirror(letter.code) : 0;
            const uint32_t code   = mirror ? mirror : letter.code;
            if (drawn && !turns(code))
                drawn->push_back({ -1, code, letter.code, 0, 0, 0, letter.start, letter.next });
        }
        return;
    }
    static hb_buffer_t* buffer = hb_buffer_create();
    hb_buffer_clear_contents(buffer);
    const uint32_t start = letters[first].start, end = letters[last - 1].next;
    hb_buffer_add_utf8(buffer, text.data(), int(text.size()), start, int(end - start));
    hb_buffer_set_direction(buffer, fromRight ? HB_DIRECTION_RTL : HB_DIRECTION_LTR);
    hb_buffer_set_script(buffer, script->script);
    hb_buffer_set_language(buffer, hb_language_from_string("und", -1));
    hb_shape(script->font.get(), buffer, nullptr, 0);
    unsigned count                     = 0;
    const hb_glyph_info_t* infos       = hb_buffer_get_glyph_infos(buffer, &count);
    const hb_glyph_position_t* places  = hb_buffer_get_glyph_positions(buffer, &count);
    for (unsigned i = 0; i < count; ++i)
    {
        const auto letter = std::upper_bound(letters.begin() + long(first), letters.begin() + long(last), infos[i].cluster,
                                [](uint32_t at, const Letter& l) { return at < l.start; })
            - 1;
        const float advance = float(places[i].x_advance) / script->unitsPerEm;
        if (drawn)
            drawn->push_back({ script->id, infos[i].codepoint, letter->code, float(places[i].x_offset) / script->unitsPerEm,
                float(places[i].y_offset) / script->unitsPerEm, advance, letter->start, letter->next });
        if (measured)
            (*measured)[std::size_t(letter - letters.begin())].advance += advance;
    }
}

Pieces make(std::string_view text, bool drawn, int fromRight)
{
    std::vector<Letter> letters;
    if (!read(text, letters) && fromRight != 1)
        return {};
    std::vector<std::size_t> letterAt(text.size() + 1, letters.size());
    for (std::size_t i = 0; i < letters.size(); ++i)
        letterAt[letters[i].start] = i;

    Pieces pieces;
    if (!drawn)
        for (const Letter& letter : letters)
        {
            const Script* script = open(letter.script);
            pieces.push_back({ script ? script->id : -1, letter.code, letter.code, 0, 0, 0, letter.start, letter.next });
        }
    const SBCodepointSequence sequence = { SBStringEncodingUTF8, const_cast<char*>(text.data()), text.size() };
    const std::unique_ptr<const _SBAlgorithm, void (*)(SBAlgorithmRef)> algorithm(SBAlgorithmCreate(&sequence), SBAlgorithmRelease);
    if (!algorithm)
        return {};
    for (std::size_t offset = 0; offset < text.size();)
    {
        const std::unique_ptr<const _SBParagraph, void (*)(SBParagraphRef)> paragraph(
            SBAlgorithmCreateParagraph(algorithm.get(), offset, text.size() - offset,
                fromRight < 0 ? SBLevel(SBLevelDefaultLTR) : SBLevel(fromRight)),
            SBParagraphRelease);
        if (!paragraph)
            return {};
        const std::size_t length = SBParagraphGetLength(paragraph.get());
        const std::unique_ptr<const _SBLine, void (*)(SBLineRef)> line(SBParagraphCreateLine(paragraph.get(), offset, length), SBLineRelease);
        if (!line)
            return {};
        const SBRun* runs = SBLineGetRunsPtr(line.get());
        for (std::size_t r = 0; r < SBLineGetRunCount(line.get()); ++r)
        {
            // From the left. Inside one direction there may be several scripts, each with its font.
            const bool right      = runs[r].level & 1;
            const std::size_t from = letterAt[runs[r].offset], to = letterAt[runs[r].offset + runs[r].length];
            std::vector<std::size_t> borders = { from };
            for (std::size_t i = from + 1; i < to; ++i)
                if (letters[i].script != letters[i - 1].script)
                    borders.push_back(i);
            borders.push_back(to);
            for (std::size_t b = 0; b + 1 < borders.size(); ++b)
            {
                const std::size_t part = right ? borders.size() - 2 - b : b;
                if (borders[part] < borders[part + 1])
                    shapeRun(text, letters, borders[part], borders[part + 1], right, drawn ? &pieces : nullptr, drawn ? nullptr : &pieces);
            }
        }
        offset += length;
    }
    return pieces;
}

} // namespace

void useFonts(std::function<ScriptFont(const std::string&)> load)
{
    loadFont = std::move(load);
}

const std::vector<ShapedPiece>& shape(const char* text, const char* end, bool drawn, int fromRight)
{
    static const Pieces none;
    // What is on the screen is asked for again in every frame.
    static std::unordered_map<std::string, Pieces> made;
    if (fromRight != 1 && !worthALook(text, end))
        return none;
    std::string key(text, end);
    key += char(drawn ? 1 : 0);
    key += char(fromRight + 1);
    const auto found = made.find(key);
    if (found != made.end())
        return found->second;
    if (made.size() >= 1000)
        made.clear();
    Pieces pieces = make(std::string_view(text, std::size_t(end - text)), drawn, fromRight);
    return made.emplace(std::move(key), std::move(pieces)).first->second;
}

bool runsFromRight(const char* text, const char* end)
{
    // The first letter that has a direction decides (Unicode's rules P2 and P3).
    const auto* bytes       = reinterpret_cast<const SBUInt8*>(text);
    const auto length       = SBUInteger(end - text);
    int isolated            = 0;
    for (SBUInteger at = 0; at < length;)
    {
        const SBBidiType type = SBCodepointGetBidiType(SBCodepointDecodeNextFromUTF8(bytes, length, &at));
        if (type == SBBidiTypeB)
            return false;
        if (type == SBBidiTypeLRI || type == SBBidiTypeRLI || type == SBBidiTypeFSI)
            ++isolated;
        else if (type == SBBidiTypePDI)
            isolated = std::max(0, isolated - 1);
        else if (isolated == 0 && type == SBBidiTypeL)
            return false;
        else if (isolated == 0 && (type == SBBidiTypeR || type == SBBidiTypeAL))
            return true;
    }
    return false;
}

bool has(unsigned int letter)
{
    return hasLetter(scriptOf(letter), letter);
}

} // namespace text
