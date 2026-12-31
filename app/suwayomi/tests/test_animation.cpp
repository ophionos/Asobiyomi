// Animated pages: which pictures each format gives, how long they show, and when the player changes them.
#include <cstdint>
#include <deque>
#include <string>
#include <vector>

#include <doctest/doctest.h>

#include "Fixtures.hpp"
#include "image/Animation.hpp"

using namespace snx;

namespace {

image::DecodeLimits limits() {
    return image::DecodeLimits{16384, 128 * core::kMiB};
}

struct Shown {
    std::string colours;  // a letter for each pixel of the first row
    int milliseconds;
    bool operator==(const Shown& o) const { return colours == o.colours && milliseconds == o.milliseconds; }
};

std::string row(const std::uint8_t* pixels, int width) {
    std::string colours;
    for (int x = 0; x < width; ++x) {
        const std::uint8_t* p = pixels + x * 4;
        colours += p[3] < 128 ? '.' : p[0] > 128 && p[1] > 128 ? 'w' : p[0] > 128 ? 'r' : p[2] > 128 ? 'b' : 'k';
    }
    return colours;
}

std::vector<Shown> round(image::Frames& frames, int width) {
    std::vector<Shown> all;
    image::RgbaImage picture;
    int milliseconds = 0;
    while (all.size() < 50 && frames.next(picture, milliseconds, net::CancelToken())) {
        all.push_back({row(picture.pixels.data(), width), milliseconds});
    }
    return all;
}

std::string le16(int n) {
    return {static_cast<char>(n & 0xFF), static_cast<char>(n >> 8)};
}

// A GIF of one row. The colours: k(black) r b w.
struct Gif {
    std::string bytes;
    explicit Gif(int width, int repeats = -1) {
        bytes = "GIF89a" + le16(width) + le16(1) + std::string("\x81\0\0", 3) +
                std::string("\0\0\0\xFF\0\0\0\0\xFF\xFF\xFF\xFF", 12);
        if (repeats >= 0) {
            bytes += "\x21\xFF\x0BNETSCAPE2.0\x03\x01" + le16(repeats) + std::string(1, '\0');
        }
    }
    // "." is see-through.
    Gif& frame(int left, const std::string& colours, int hundredths, int disposal) {
        bytes += "\x21\xF9\x04" + std::string(1, static_cast<char>(disposal << 2 | 1)) + le16(hundredths) + std::string("\x04\0", 2);
        bytes += "\x2C" + le16(left) + le16(0) + le16(static_cast<int>(colours.size())) + le16(1) + std::string(1, '\0');
        // Codes of 4 bits, with "clear" (8) before each, so that no table grows; 9 is the end.
        std::string data;
        for (const char c : colours) {
            const int index = c == 'k' ? 0 : c == 'r' ? 1 : c == 'b' ? 2 : c == 'w' ? 3 : 4;
            data += static_cast<char>(8 | index << 4);
        }
        data += '\x09';
        bytes += '\x03';
        // In blocks of one byte: what is left after the last pixel must be stepped over.
        for (const char c : data) {
            bytes += '\x01';
            bytes += c;
        }
        bytes += '\0';
        return *this;
    }
    std::string end() const { return bytes + "\x3B"; }
};

// Works when it is told to, like another thread that is as fast as the test wants.
struct Bench {
    std::deque<std::function<void()>> work;
    void run() {
        while (!work.empty()) {
            auto next = std::move(work.front());
            work.pop_front();
            next();
        }
    }
};

struct Stage {
    Bench bench;
    image::ImagePtr still;
    std::unique_ptr<image::Player> player;
    std::string shown;

    explicit Stage(const std::string& file, core::ImageSize box = {0, 0}) {
        auto first = image::decodeImage(file, box, limits(), net::CancelToken());
        REQUIRE(first.ok());
        still = std::make_shared<const image::DecodedImage>(std::move(first).value(), 2048, image::sniffFormat(file), core::ImageSize{},
                                                            false, std::make_shared<const std::string>(file));
        shown = row(still->pixels(), still->size().width);
        player = std::make_unique<image::Player>(still, [this](std::function<void()> w) { bench.work.push_back(std::move(w)); },
                                                 limits(), 2048);
    }
    std::string at(std::int64_t ms, bool working = true) {
        if (const image::ImagePtr next = player->advance(ms)) {
            CHECK(next->size() == still->size());
            shown = row(next->pixels(), next->size().width);
        }
        if (working) {
            bench.run();
        }
        return shown;
    }
};

}  // namespace

TEST_SUITE("animation") {
    TEST_CASE("each format gives its pictures, their times, and the same again") {
        struct Case {
            const char* file;
            int first, second, plays;
        };
        for (const Case& c : {Case{"animated.gif", 100, 100, 0}, Case{"animated.webp", 200, 200, 0}, Case{"animated.avif", 70, 200, 3},
                              Case{"animated.jxl", 100, 100, 0}}) {
            CAPTURE(c.file);
            const std::string file = readFixture(std::string("images/") + c.file);
            CHECK(image::readHeader(file).value().animated);
            const auto frames = image::openFrames(file, limits());
            REQUIRE(frames);
            for (int i = 0; i < 2; ++i) {
                const auto pictures = round(*frames, 1);
                REQUIRE(pictures.size() == 2);
                CHECK(pictures[0].colours == "r");
                CHECK(pictures[1].colours == "b");
                CHECK(pictures[0].milliseconds == c.first);
                CHECK(pictures[1].milliseconds == c.second);
                CHECK(frames->plays == c.plays);
                CHECK(frames->rewind());
            }
            // Cut short or changed: fewer pictures or other ones, never a crash.
            for (std::size_t at = 2; at < file.size(); at += 3) {
                std::string changed = file;
                changed[at] = static_cast<char>(changed[at] ^ 0x5A);
                for (const std::string& broken : {file.substr(0, at), changed}) {
                    if (const auto some = image::openFrames(broken, limits())) {
                        round(*some, 1);
                        some->rewind();
                        round(*some, 1);
                    }
                }
            }
        }
    }

    TEST_CASE("a page with one picture is no animation, nor is one too large for the memory") {
        for (const char* name : {"small.gif", "lossless.webp", "page.avif", "page.jxl", "alpha-p1.jpg", "beta-p1.png"}) {
            CAPTURE(name);
            const std::string file = readFixture(std::string("images/") + name);
            CHECK_FALSE(image::readHeader(file).value().animated);
            CHECK_FALSE(image::openFrames(file, limits()));
        }
        CHECK_FALSE(image::openFrames(readFixture("images/animated.gif"), {16384, 16 * 1024 - 1}));
        CHECK(image::decodeImage(readFixture("images/animated.gif"), {0, 0}, {16384, 16 * 1024}, net::CancelToken()).ok());
    }

    TEST_CASE("GIF: a frame draws over the last one, which stays, is cleared, or goes back to what was before") {
        const std::string file = Gif(4, 2)
                                     .frame(0, "rrrr", 5, 1)
                                     .frame(1, "b.", 6, 3)   // over the second pixel, and gone afterwards
                                     .frame(3, "w", 7, 2)    // cleared afterwards
                                     .frame(0, "k", 8, 0)
                                     .frame(3, "bb", 9, 0)  // reaches out of the picture
                                     .end();
        const auto frames = image::openFrames(file, limits());
        REQUIRE(frames);
        const std::vector<Shown> expected{{"rrrr", 50}, {"rbrr", 60}, {"rrrw", 70}, {"krr.", 80}, {"krrb", 90}};
        CHECK(round(*frames, 4) == expected);
        CHECK(frames->plays == 3);
        CHECK(frames->rewind());
        CHECK(round(*frames, 4) == expected);
        const std::string silent = Gif(1).frame(0, "r", 1, 0).frame(0, "b", 1, 0).end();
        const auto once = image::openFrames(silent, limits());
        REQUIRE(once);
        round(*once, 1);
        CHECK(once->plays == 1);
    }

    TEST_CASE("the player shows each picture as long as it should, as often as the file says") {
        Stage s(Gif(1, 1).frame(0, "r", 10, 0).frame(0, "b", 20, 0).frame(0, "w", 0, 0).end());  // twice; 0 counts as 100 ms
        std::string seen;
        for (int ms = 1000; ms <= 2000; ms += 50) {
            seen += s.at(ms);
        }
        // In steps of 50 ms: 2 of red, 4 of blue, 2 of white, and again; the last picture stays.
        CHECK(seen == "rrbbbbwwrrbbbbwwwwwww");
        CHECK(s.bench.work.empty());
    }

    TEST_CASE("a slow decoder makes it slower, and a player may go while its picture is decoded") {
        Stage s(Gif(1, 0).frame(0, "r", 10, 0).frame(0, "b", 10, 0).end());
        s.at(0);
        s.at(10, false);  // red counts from here
        CHECK(s.at(500, false) == "r");
        s.bench.run();
        CHECK(s.at(510) == "b");
        CHECK(s.at(560) == "b");  // a picture doesn't make up for what the last one took too long
        CHECK(s.at(610) == "r");
        s.at(710, false);
        REQUIRE_FALSE(s.bench.work.empty());
        s.player.reset();
        s.bench.run();
    }

    TEST_CASE("the pictures are as large as the one that was there first") {
        Stage s(readFixture("images/animated.webp"), {8, 8});
        CHECK(s.still->size() == core::ImageSize{8, 8});
        for (int ms = 0; ms < 5000 && s.shown[0] == 'r'; ms += 20) {
            s.at(ms);
        }
        CHECK(s.shown == "bbbbbbbb");
    }
}
