#include "benchmark.hpp"

#include <array>
#include <atomic>
#include <chrono>
#include <cmath>
#include <ctime>
#include <fstream>
#include <iterator>

#include "image/Animation.hpp"
#include "image/Decode.hpp"
#include "images.hpp"
#include "ui/reader/Colors.hpp"

#ifdef __SWITCH__
extern "C" void asobi_console(char* out, size_t size); // switch/nx.c
#endif

using namespace brls::literals;

namespace benchmark
{

namespace image = snx::image;
using Clock     = std::chrono::steady_clock;

static double since(Clock::time_point start)
{
    return std::chrono::duration<double, std::milli>(Clock::now() - start).count();
}

static std::string read(const std::string& path)
{
    std::ifstream file(path, std::ios::binary);
    return { std::istreambuf_iterator<char>(file), {} };
}

std::vector<std::string> console()
{
    const std::time_t now = std::time(nullptr);
    char time[32] = "";
    std::strftime(time, sizeof time, "%Y-%m-%d %H:%M", std::localtime(&now));
    std::string how = "a PC";
#ifdef __SWITCH__
    char text[128];
    asobi_console(text, sizeof text);
    how = text;
#endif
    return { std::string(time) + ", " + how };
}

// ---- Decoding ----

Decoding::Decoding(Line line, std::function<void()> done)
    : line(std::move(line))
    , done(std::move(done))
{
    const uint64_t stack = images::profile().decodeThreadStackBytes;
    both                 = std::make_unique<image::WorkerPool>(2, stack);
    first                = std::make_unique<image::WorkerPool>(1, stack);
    first->post(0, [this] { measure(); });
}

Decoding::~Decoding()
{
    *alive = false;
    stop.cancel();
    first->stop();
    both->stop();
}

void Decoding::say(const std::string& text)
{
    brls::sync([this, text, alive = alive] {
        if (*alive)
            line(text);
    });
}

void Decoding::measure()
{
    const image::DecodeLimits limits = image::decodeLimitsFrom(images::profile());
    // Milliseconds for one, or less than 0 if it can't be decoded: there may be too little memory.
    const auto decode = [&](const std::string& bytes, snx::core::ImageSize box, int times) {
        const auto start = Clock::now();
        for (int i = 0; i < times; i++)
            if (!image::decodeImage(bytes, box, limits, stop).ok())
                return -1.0;
        return since(start) / times;
    };
    for (const auto& [file, name] : std::vector<std::pair<std::string, std::string>> { { "test-page.jpg", "JPEG" }, { "test-page.png", "PNG" },
             { "test-page.avif", "AVIF" }, { "test-page.jxl", "JPEG XL" }, { "test-strip.webp", "WebP, a strip" } })
    {
        const std::string bytes = read(std::string(BRLS_ASSET("")) + file);
        const auto header       = image::readHeader(bytes);
        const bool strip        = file == "test-strip.webp";
        const double whole = decode(bytes, { 0, 0 }, strip ? 1 : 4), small = decode(bytes, strip ? snx::core::ImageSize { 640, 0 } : snx::core::ImageSize { 0, 720 }, strip ? 1 : 4);
        if (stop.cancelled())
            return;
        if (!header.ok() || whole < 0 || small < 0)
            say("FAILED decoding " + name + ", or too little memory for it");
        else
            say(fmt::format("decoding {}, {} x {}: {:.1f} ms whole, {:.1f} ms for a screen of 720 lines", name, header.value().size.width,
                header.value().size.height, whole, small));
    }

    const std::string page = read(BRLS_ASSET("test-page.jpg"));
    auto pixels            = image::decodeImage(page, { 0, 0 }, limits, stop);
    auto strip             = image::decodeImage(read(BRLS_ASSET("test-strip.webp")), { 640, 0 }, limits, stop);
    if (stop.cancelled())
        return;
    if (pixels.ok() && strip.ok())
    {
        auto start = Clock::now();
        image::findContent(pixels.value());
        const double borders = since(start);
        start                = Clock::now();
        image::findSides(strip.value());
        const double sides = since(start);
        start              = Clock::now();
        image::toGray(pixels.value());
        say(fmt::format("grayscale {:.1f} ms, borders of a page {:.1f} ms, borders of a strip {:.1f} ms", since(start), borders, sides));
    }

    for (const auto& [file, name] : std::vector<std::pair<std::string, std::string>> { { "moving.webp", "WebP" }, { "moving.avif", "AVIF" }, { "moving.jxl", "JPEG XL" } })
    {
        const std::string bytes = read(std::string(BRLS_ASSET("benchmark/")) + file);
        const auto frames       = image::openFrames(bytes, limits);
        image::RgbaImage picture;
        int shows = 0, count = 0;
        double longest   = 0;
        const auto start = Clock::now();
        for (auto one = start; frames && frames->next(picture, shows, stop); one = Clock::now(), count++)
            longest = std::max(longest, since(one));
        if (stop.cancelled())
            return;
        if (count == 0)
            say("FAILED decoding an animated " + name + ", or too little memory for it");
        else
            say(fmt::format("animated {}, {} x {}: {:.1f} ms for each picture, {:.1f} ms at most", name, picture.size.width, picture.size.height,
                since(start) / count, longest));
    }

    // Eight pages on one thread, then on two: whether the second core helps.
    const double alone = decode(page, { 0, 0 }, 8);
    auto left          = std::make_shared<std::atomic<int>>(8);
    const auto start   = Clock::now();
    for (int i = 0; i < 8; i++)
        both->post(0, [this, page, limits, left, alone, start] {
            image::decodeImage(page, { 0, 0 }, limits, stop);
            if (--*left > 0 || stop.cancelled())
                return;
            say(fmt::format("8 pages decoded: {:.0f} ms on one thread, {:.0f} ms on two", alone * 8, since(start)));
            brls::sync([this, alive = alive] {
                if (*alive)
                    done();
            });
        });
}

// ---- Drawing ----

// One part after the other, each for some frames.
class Stage : public brls::Box
{
  public:
    Stage(Line line, std::function<void()> done)
        : line(std::move(line))
        , done(std::move(done))
    {
        setFocusable(true);
        setHideHighlight(true);
        setGrow(1);
        const auto limits = image::decodeLimitsFrom(images::profile());
        const auto load   = [&](const std::string& path, snx::core::ImageSize box, image::ImageFormat format) -> image::ImagePtr {
            auto pixels = image::decodeImage(read(path), box, limits, snx::net::CancelToken());
            if (!pixels.ok())
                return nullptr;
            const auto size = pixels.value().size;
            return std::make_shared<image::DecodedImage>(std::move(pixels).value(), images::profile().maxTextureSide, format, size);
        };
        page  = load(BRLS_ASSET("test-page.jpg"), { 0, 0 }, image::ImageFormat::Jpeg);
        strip = load(BRLS_ASSET("test-strip.webp"), { 640, 0 }, image::ImageFormat::Webp);
        cover = load(BRLS_ASSET("test-page.jpg"), { 160, 240 }, image::ImageFormat::Jpeg);
    }

    ~Stage() override { clear(); }

    void draw(NVGcontext* vg, float x, float y, float width, float height, brls::Style, brls::FrameContext*) override
    {
        invalidate();
        if (part >= PARTS || !page || !strip || !cover)
        {
            if (!std::exchange(ended, true))
                brls::sync([line = line, done = done, whole = page && strip && cover] {
                    if (!whole)
                        line("FAILED drawing: the test pages could not be decoded");
                    done();
                });
            return;
        }
        // The first frames of a part still show what its start costs, and its pictures are made in them.
        const auto now = Clock::now();
        if (frame > SETTLE)
        {
            const double ms = std::chrono::duration<double, std::milli>(now - before).count();
            all += ms;
            longest = std::max(longest, ms);
            slow += ms > 20;
        }
        before = now;

        nvgBeginPath(vg);
        nvgRect(vg, x, y, width, height);
        nvgFillColor(vg, nvgRGB(0, 0, 0));
        nvgFill(vg);
        switch (part)
        {
            case 0:
            case 1:
                if (frame == 0)
                    add(*page, 0);
                put(vg, textures[0], x + (width - height / 1.5f) / 2, y, height / 1.5f, height);
                if (part == 1)
                {
                    snx::ui::invertColors(vg, x, y, width, height, 1);
                    snx::ui::tintColors(vg, x, y, width, height, nvgRGB(255, 220, 170));
                }
                break;
            case 2:
                turn(vg, x, y, width, height);
                break;
            case 3:
                scroll(vg, x, y, height);
                break;
            case 4:
                covers(vg, x, y, height);
                break;
        }
        if (++frame == SETTLE + FRAMES)
            next();
    }

  private:
    static constexpr int PARTS = 5, SETTLE = 10, FRAMES = 120;

    // Hands a picture to the graphics chip, which borealis waits for.
    void add(const image::DecodedImage& from, size_t tile)
    {
        const auto& rect       = from.tiles()[tile];
        const uint8_t* pixels  = from.tilePixels(tile, scratch);
        const auto start       = Clock::now();
        const int texture      = nvgCreateImageRGBA(brls::Application::getNVGContext(), rect.width, rect.height, 0, pixels);
        const double ms        = since(start);
        handed++;
        handing += ms;
        handedLongest = std::max(handedLongest, ms);
        textures.push_back(texture);
    }

    void dropFirst()
    {
        nvgDeleteImage(brls::Application::getNVGContext(), textures.front());
        textures.erase(textures.begin());
    }

    void clear()
    {
        while (!textures.empty())
            dropFirst();
    }

    static void put(NVGcontext* vg, int texture, float x, float y, float width, float height)
    {
        nvgBeginPath(vg);
        nvgRect(vg, x, y, width, height);
        nvgFillPaint(vg, nvgImagePattern(vg, x, y, width, height, 0, texture, 1));
        nvgFill(vg);
    }

    // A page every quarter of a second: the next one is made while this one slides away.
    void turn(NVGcontext* vg, float x, float y, float width, float height)
    {
        constexpr int TURN = 15;
        if (frame % TURN == 0)
        {
            add(*page, 0);
            if (textures.size() > 2)
                dropFirst();
        }
        const float moved = width * (frame % TURN) / TURN;
        for (size_t i = 0; i < textures.size(); i++)
            put(vg, textures[i], x + (width - height / 1.5f) / 2 - moved + width * i, y, height / 1.5f, height);
    }

    // A strip whose tiles come and go.
    void scroll(NVGcontext* vg, float x, float y, float height)
    {
        constexpr float SPEED = 40, WIDTH = 640;
        const auto& tiles     = strip->tiles();
        const float shown = WIDTH / strip->size().width, tall = tiles[0].height * shown;
        const float top = frame * SPEED;
        while (made * tall < top + height * 1.5f)
            add(*strip, made++ % std::max<size_t>(1, tiles.size() - 1));
        while (textures.size() > 1 && (made - textures.size() + 1) * tall < top)
            dropFirst();
        for (size_t i = 0; i < textures.size(); i++)
            put(vg, textures[i], x + 320, y + (made - textures.size() + i) * tall - top, WIDTH, tall);
    }

    // Rows of covers, one new cover in a frame at most, as in the library.
    void covers(NVGcontext* vg, float x, float y, float height)
    {
        constexpr int COLUMNS   = 6;
        constexpr float ACROSS = 200, DOWN = 270;
        const float top = frame * 12.0f;
        if (made < (top + height + DOWN) / DOWN * COLUMNS)
        {
            add(*cover, 0);
            made++;
        }
        if (textures.size() > 1 && std::floor((made - textures.size()) / COLUMNS + 1.0f) * DOWN < top)
            dropFirst();
        for (size_t i = 0; i < textures.size(); i++)
        {
            const size_t place = made - textures.size() + i;
            put(vg, textures[i], x + 50 + place % COLUMNS * ACROSS, y + place / COLUMNS * DOWN - top, 160, 240);
        }
    }

    void next()
    {
        static const std::array<const char*, PARTS> names { "a page that stays", "the same, inverted and tinted", "turning pages", "a long strip", "covers" };
        std::string text = fmt::format("drawing {}: {:.1f} ms for each frame, {:.0f} ms at most, {} of {} over 20 ms", names[part], all / (FRAMES - 1), longest, slow, FRAMES - 1);
        if (part != 1)
            text += fmt::format(", handed over in {:.1f} ms, {:.1f} ms at most", handing / std::max(1, handed), handedLongest);
        line(text);
        if (part != 0)
            clear();
        part++;
        frame = slow = handed = 0;
        made                  = 0;
        all = longest = handing = handedLongest = 0;
        if (part == 1)
            frame = 1;
    }

    Line line;
    std::function<void()> done;
    image::ImagePtr page, strip, cover;
    std::vector<int> textures;
    std::vector<uint8_t> scratch;
    Clock::time_point before;
    bool ended = false;
    int part = 0, frame = 0, slow = 0, handed = 0;
    size_t made = 0;
    double all = 0, longest = 0, handing = 0, handedLongest = 0;
};

Drawing::Drawing(Line line, std::function<void()> done, std::function<void()> left)
    : line(std::move(line))
    , done(std::move(done))
    , left(std::move(left))
{
}

brls::View* Drawing::createContentView()
{
    auto* stage = new Stage(line, [done = done] { brls::Application::popActivity(brls::TransitionAnimation::NONE, done); });
    stage->registerAction("hints/back"_i18n, brls::BUTTON_B, [left = left](brls::View*) {
        brls::Application::popActivity(brls::TransitionAnimation::NONE, left);
        return true;
    });
    return stage;
}

} // namespace benchmark
