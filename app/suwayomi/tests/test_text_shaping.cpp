// Asobiyomi: text whose letters join, move or run from the right (app/text).
#include <doctest/doctest.h>

#include <fstream>
#include <iterator>
#include <map>
#include <set>

#include "Shaping.hpp"

namespace {

// Loads the fonts as the app does. The number of a font says which one was asked for.
std::map<std::string, int> ids;

void open() {
    static bool done = false;
    if (done) {
        return;
    }
    done = true;
    text::useFonts([](const std::string& script) -> text::ScriptFont {
        std::ifstream file(SCRIPT_FONTS + script + ".ttf", std::ios::binary);
        static std::map<std::string, std::string> files;
        std::string& data = files[script] = std::string(std::istreambuf_iterator<char>(file), {});
        const int id = int(ids.size()) + 1;
        ids[script] = id;
        return {data.data(), data.size(), id};
    });
}

std::vector<ShapedPiece> pieces(const std::string& text, bool drawn, int fromRight = -1) {
    open();
    return text::shape(text.data(), text.data() + text.size(), drawn, fromRight);
}

float width(const std::vector<ShapedPiece>& all) {
    float sum = 0;
    for (const auto& piece : all) {
        sum += piece.advance;
    }
    return sum;
}

// The letters from left to right, for texts whose letters have one byte or are of a script with a font.
std::string leftToRight(const std::string& text, int fromRight = -1) {
    std::string out;
    for (const auto& piece : pieces(text, true, fromRight)) {
        out += piece.font < 0 ? std::string(1, char(piece.code)) : text.substr(piece.start, piece.next - piece.start);
    }
    return out;
}

bool fromRight(const std::string& text) { return text::runsFromRight(text.data(), text.data() + text.size()); }

}  // namespace

TEST_CASE("text that needs no shaping is left to nanovg") {
    for (const char* text : {"", "Plain", "Žluťoučký kůň – “déjà vu”", "日本語のテキスト 한국어", "ไทย ★ 😀"}) {
        CHECK(pieces(text, true).empty());
        CHECK(pieces(text, false).empty());
        CHECK_FALSE(fromRight(text));
    }
}

TEST_CASE("Hebrew runs from the right, with Latin words and numbers from the left") {
    CHECK(leftToRight("אבג") == "גבא");
    CHECK(leftToRight("אב Tom 12, ג") == "ג ,Tom 12 בא");
    CHECK(leftToRight("Tom אב!") == "Tom בא!");
    CHECK(leftToRight("(אב)") == "(בא)");
    CHECK(fromRight("(אב)"));
    CHECK_FALSE(fromRight("Tom אב"));
}

TEST_CASE("a line takes its direction from its paragraph") {
    CHECK(leftToRight("Tom!", 1) == "!Tom");
    CHECK(leftToRight("(Tom", 1) == "Tom)");
    CHECK(leftToRight("Tom אב", 1) == "בא Tom");
    CHECK(leftToRight("אב Tom", 0) == "בא Tom");
    CHECK(fromRight("\u200FTom"));
    CHECK_FALSE(fromRight("Tom\nאב"));
}

TEST_CASE("Arabic letters join") {
    const auto alone = pieces("س", true), three = pieces("سسس", true);
    // A letter without dots: the font draws dots as shapes of their own.
    REQUIRE(alone.size() == 1);
    // The first, the middle and the last letter have shapes of their own.
    std::set<unsigned> shapes;
    for (const auto& piece : three) {
        shapes.insert(piece.code);
    }
    CHECK(shapes.size() == 3);
    CHECK(shapes.count(alone[0].code) == 0);
    CHECK(width(three) < 3 * width(alone));
    // Two letters, one shape.
    CHECK(width(pieces("لا", true)) < width(pieces("ل", true)) + width(pieces("ا", true)));
}

TEST_CASE("Indian vowels stand where they belong") {
    // Written after the letter, shown before it.
    const std::string ki = "कि";
    const auto drawn = pieces(ki, true);
    REQUIRE(drawn.size() == 2);
    CHECK(drawn[1].code == pieces("क", true)[0].code);
    // Three letters in one shape: k, the sign that joins, sh.
    CHECK(pieces("क्ष", true).size() == 1);
}

TEST_CASE("measuring gives one piece for each letter, in reading order, and the same width") {
    for (const std::string text : {"السلام عليكم", "שָׁלוֹם", "क्षत्रिय और हिन्दी", "বাংলা", "ਪੰਜਾਬੀ ਬਿੱਲੀ", "ગુજરાતી", "ଓଡ଼ିଆ", "தமிழ்", "తెలుగు ప్రయాణం",
             "ಕನ್ನಡ", "മലയാളം യാത്ര", "සිංහල ශ්‍රී", "ab אב\nגד cd", "سلام\n\n"}) {
        CAPTURE(text);
        const auto drawn = pieces(text, true), measured = pieces(text, false);
        CHECK(width(drawn) == doctest::Approx(width(measured)));
        unsigned at = 0;
        for (const auto& piece : measured) {
            CHECK(piece.start == at);
            at = piece.next;
        }
        CHECK(at == text.size());
        // 0 is the box for a letter that a font lacks.
        for (const auto& piece : drawn) {
            CHECK_FALSE((piece.font >= 0 && piece.code == 0));
        }
    }
}

TEST_CASE("every script has its font") {
    open();
    for (const unsigned letter : {0x05D0, 0x0628, 0x0915, 0x0995, 0x0A15, 0x0A95, 0x0B15, 0x0B95, 0x0C15, 0x0C95, 0x0D15, 0x0D9A}) {
        CHECK(text::has(letter));
    }
    CHECK_FALSE(text::has('a'));
    CHECK(ids.size() == 12);
}

TEST_CASE("damaged text does no harm") {
    for (const std::string text : {"\xD7", "א\xE0\xA4", "\xFF\xD8\xA8", "क\xCC"}) {
        const auto measured = pieces(text, false);
        CHECK((measured.empty() || measured.back().next == text.size()));
        pieces(text, true, 1);
    }
}
