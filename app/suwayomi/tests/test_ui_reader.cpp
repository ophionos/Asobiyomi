// The reader's two models on a made-up core: three chapters of 10, 10 and 4 pages.
#include <chrono>
#include <cstring>
#include <map>
#include <set>
#include <thread>

#include <png.h>

#include "Fixtures.hpp"
#include "image/ImageLoader.hpp"
#include "ui/reader/ReaderModel.hpp"
#include "ui/reader/StripModel.hpp"

using namespace snx;
using core::Side;
using Shown = ui::ReaderPage::State;

namespace {

// A grey page of 800 pixels' width with white borders.
std::string bordered(int height, int left, int right, int top = 0, int bottom = 0) {
    std::vector<std::uint8_t> pixels(800 * static_cast<std::size_t>(height) * 3, 255);
    for (int y = top; y < height - bottom; ++y) {
        std::memset(&pixels[(static_cast<std::size_t>(y) * 800 + left) * 3], 128, static_cast<std::size_t>(800 - left - right) * 3);
    }
    png_image png{};
    png.version = PNG_IMAGE_VERSION;
    png.width = 800;
    png.height = static_cast<png_uint_32>(height);
    png.format = PNG_FORMAT_RGB;
    png_alloc_size_t size = 0;
    png_image_write_to_memory(&png, nullptr, &size, 0, pixels.data(), 0, nullptr);
    std::string file(size, 0);
    REQUIRE(png_image_write_to_memory(&png, file.data(), &size, 0, pixels.data(), 0, nullptr));
    file.resize(size);
    return file;
}

struct World : ui::Backend, image::Fetcher {
    std::map<std::int64_t, int> chapters{{1, 10}, {2, 10}, {3, 4}};
    std::map<std::int64_t, ui::Chapter> facts;
    std::vector<ui::Progress> saved;
    std::vector<std::string> fetched;
    std::set<std::string> wide, broken, fresh;
    std::map<std::string, std::string> own;  // pages that aren't like the others
    std::string error;
    std::int64_t now = 1000;
    std::map<std::uint64_t, std::function<void()>> waiting;
    std::uint64_t last = 0;
    std::string page = readFixture("images/alpha-p1.jpg"), spread = readFixture("images/beta-spread.png");
    image::ImageLoader loader{*this, core::RuntimeProfile{}};

    ui::Chapter chapter(std::int64_t id) {
        ui::Chapter c = facts.count(id) ? facts[id] : ui::Chapter{};
        c.id = id;
        c.name = "Chapter " + std::to_string(id);
        return c;
    }
    void pages(std::int64_t id, net::CancelToken cancel,
               std::function<void(const ui::ChapterPages&, const ui::ReaderError&)> done) override {
        waiting[++last] = [=] {
            if (cancel.cancelled()) return;
            if (!error.empty()) return done({}, {error, ""});
            ui::ChapterPages list{chapter(id), {}, {}, chapters[id]};
            if (chapters.count(id - 1)) list.previous = chapter(id - 1);
            if (chapters.count(id + 1)) list.next = chapter(id + 1);
            done(list, {});
        };
    }
    std::string pageName(std::int64_t id, int index) override { return std::to_string(id) + "/" + std::to_string(index); }
    std::vector<int> onCard;  // chapter, from, count
    void ahead(std::int64_t id, int from, int count) override { onCard = {static_cast<int>(id), from, count}; }
    void save(const ui::Progress& p) override {
        saved.push_back(p);
        facts[p.chapter].lastPage = p.finished ? 0 : p.page;
        facts[p.chapter].read |= p.finished;
    }
    std::uint64_t fetch(const std::string& url, bool isFresh, std::function<void(Answer)> done) override {
        fetched.push_back(url);
        if (isFresh) fresh.insert(url);
        waiting[++last] = [=] {
            done(broken.count(url) ? Answer{"", "timeout", ""} : Answer{own.count(url) ? own[url] : wide.count(url) ? spread : page, "", ""});
        };
        return last;
    }
    void cancel(std::uint64_t id) override { waiting.erase(id); }

    void settle() {
        for (int quiet = 0; quiet < 3;) {
            quiet = waiting.empty() && loader.idle() ? quiet + 1 : 0;
            while (!waiting.empty()) {
                const auto run = waiting.begin()->second;
                waiting.erase(waiting.begin());
                run();
            }
            loader.poll();
            std::this_thread::sleep_for(std::chrono::milliseconds(1));
        }
    }
};

struct Paged : World {
    ui::ReaderModel model;
    explicit Paged(core::ReadingDirection direction = core::ReadingDirection::RightToLeft)
        : model(*this, loader, direction, core::PageFit::Screen, options(*this)) {}
    static ui::ReaderOptions options(World& w) {
        ui::ReaderOptions o;
        o.pagesAheadOnCard = 6;
        o.clock = [&w] { return w.now; };
        return o;
    }
    void open(std::int64_t chapter, int page) {
        model.open(chapter, page);
        settle();
    }
};

struct Strip : World {
    ui::StripModel model;
    Strip() : model(*this, loader, options(*this)) {}
    static ui::StripOptions options(World& w) {
        ui::StripOptions o;
        o.pagesAheadOnCard = 6;
        o.clock = [&w] { return w.now; };
        return o;
    }
};

}  // namespace

TEST_SUITE("reader") {
    TEST_CASE("it loads the pages around, and lets go of the others") {
        Paged r;
        r.open(1, 4);
        CHECK(r.model.position() == 4);
        CHECK(r.fetched[0] == "1/4");  // the page on screen before all others
        for (int i = 0; i < 10; ++i) {
            CHECK((r.model.page(i).state == Shown::Ready) == (i >= 3 && i <= 7));
        }
        r.model.step(1);
        CHECK(r.model.current().state == Shown::Ready);  // no wait
        r.settle();
        CHECK(r.model.page(3).state == Shown::Waiting);
        CHECK(r.model.page(8).state == Shown::Ready);
        CHECK(r.onCard == std::vector<int>{1, 6, 6});  // more of them wait on the card
        r.model.park();
        CHECK(r.onCard[2] == 0);
    }

    TEST_CASE("right to left, the left side goes on") {
        Paged r;
        r.open(1, 4);
        r.model.turn(Side::Left);
        CHECK(r.model.position() == 5);
        r.model.setDirection(core::ReadingDirection::LeftToRight);
        r.model.turn(Side::Left);
        CHECK(r.model.position() == 4);
    }

    TEST_CASE("over the end into the next chapter, which is there already, and back to the last page") {
        Paged r;
        r.open(1, 9);
        CHECK(r.model.nextChapterReady());
        CHECK(r.model.step(1));
        CHECK_FALSE(r.model.onPage());
        CHECK(r.model.nextChapter()->name == "Chapter 2");
        CHECK(r.model.step(1));
        CHECK(r.model.state() == ui::ReaderModel::State::Ready);  // at once
        CHECK(r.model.chapter().id == 2);
        CHECK(r.model.current().state == Shown::Ready);
        r.settle();
        r.model.step(-1);
        CHECK(r.model.position() == -1);
        r.model.step(-1);
        r.settle();
        CHECK(r.model.chapter().id == 1);
        CHECK(r.model.position() == 9);
    }

    TEST_CASE("the menu goes to the chapter beside, which is where it was left, and this one isn't read by it") {
        Paged r;
        r.facts[1].lastPage = 3;
        r.facts[3].read = true;
        r.facts[3].lastPage = 2;
        r.open(2, 5);
        CHECK(r.model.openBeside(1));
        CHECK_FALSE(r.model.openBeside(1));  // it is still loading
        r.settle();
        CHECK(r.model.chapter().id == 3);
        CHECK(r.model.position() == 0);
        CHECK_FALSE(r.model.openBeside(1));
        CHECK_FALSE(r.facts[2].read);
        CHECK(r.facts[2].lastPage == 5);
        r.model.openBeside(-1);
        r.settle();
        CHECK(r.model.position() == 5);
        r.model.openBeside(-1);
        r.settle();
        CHECK(r.model.chapter().id == 1);
        CHECK(r.model.position() == 3);
    }

    TEST_CASE("without the page between, one step goes from chapter to chapter, both ways") {
        Paged r;
        r.model.setBetween(false);
        r.open(1, 9);
        CHECK(r.model.step(1));
        CHECK(r.model.chapter().id == 2);
        CHECK(r.model.position() == 0);
        CHECK(r.model.current().state == Shown::Ready);
        CHECK(r.facts[1].read);
        CHECK_FALSE(r.facts[2].read);
        r.settle();
        CHECK(r.model.step(-1));
        CHECK(r.model.chapter().id == 1);
        CHECK(r.model.position() == 9);
        r.settle();
        r.model.goTo(0);
        r.settle();
        CHECK(r.model.step(-1));
        CHECK_FALSE(r.model.onPage());  // there is no chapter before it
    }

    TEST_CASE("the page between comes when chapters are missing, or the next one isn't there") {
        Paged r;
        r.model.setBetween(false);
        r.facts[2].skipped = 3;
        r.open(1, 9);
        r.model.step(1);
        CHECK(r.model.chapter().id == 1);
        CHECK_FALSE(r.model.onPage());
        r.model.step(1);
        r.settle();
        CHECK(r.model.chapter().id == 2);
        r.model.step(-1);
        CHECK(r.model.position() == -1);  // and going back

        Paged s;
        s.model.setBetween(false);
        s.open(1, 0);
        s.error = "offline";
        s.model.goTo(9);
        s.settle();
        s.model.step(1);
        CHECK(s.model.chapter().id == 1);
        CHECK_FALSE(s.model.onPage());
    }

    TEST_CASE("the first and the last chapter end there") {
        Paged r;
        r.open(3, 3);
        r.model.step(1);
        CHECK(r.model.nextChapter() == nullptr);
        CHECK_FALSE(r.model.step(1));
        Paged first;
        first.open(1, 0);
        first.model.step(-1);
        CHECK_FALSE(first.model.step(-1));
    }

    TEST_CASE("progress: the start, every five seconds, and the last page at once") {
        Paged r;
        r.open(1, 6);
        r.model.onFrame();
        CHECK(r.saved.empty());
        r.now += 5000;
        r.model.onFrame();
        REQUIRE(r.saved.size() == 1);
        CHECK(r.saved[0].page == 6);
        CHECK(r.saved[0].milliseconds == 5000);
        r.now += 1000;
        r.model.step(1);
        r.model.onFrame();
        CHECK(r.saved.size() == 1);
        r.model.step(1);
        r.model.step(1);
        REQUIRE(r.saved.size() == 2);
        CHECK(r.saved[1].finished);
        CHECK(r.saved[1].milliseconds == 1000);
        // Leafing back doesn't make it unread.
        r.now += 9000;
        r.model.step(-1);
        r.model.saveNow();
        CHECK(r.saved.back().finished);
    }

    TEST_CASE("closing saves, and a break isn't counted as reading") {
        std::vector<ui::Progress> saved;
        {
            Paged r;
            r.open(2, 1);
            r.now += 3600 * 1000;
            r.model.saveNow();
            r.model.step(1);
            r.model.saveNow();
            saved = r.saved;
        }
        REQUIRE(saved.size() == 2);
        CHECK(saved[0].milliseconds == 5 * 60 * 1000);
        CHECK(saved[1].page == 2);
    }

    TEST_CASE("a night asleep isn't counted as hours of reading") {
        Paged r;
        r.open(2, 0);
        r.now += 20 * 1000;
        r.model.step(1);
        r.model.saveNow();  // as the app does when it loses the focus
        r.now += 8 * 3600 * 1000;
        r.model.step(1);
        r.now += 10 * 1000;
        r.model.step(1);
        r.model.saveNow();
        std::int64_t all = 0;
        for (const auto& one : r.saved) {
            all += one.milliseconds;
        }
        CHECK(all <= (20 + 5 * 60 + 10) * 1000);
        CHECK(all >= 30 * 1000);
    }

    TEST_CASE("a page that failed is asked for again, not from the card") {
        Paged r;
        r.broken = {"1/0", "1/1", "1/2", "1/3"};
        r.open(1, 0);
        CHECK(r.model.current().state == Shown::Failed);
        CHECK(r.model.current().error.message == "timeout");
        r.broken.clear();
        r.model.retryPage();
        r.settle();
        CHECK(r.model.current().state == Shown::Ready);
        CHECK(r.fresh == std::set<std::string>{"1/0"});
        CHECK(r.model.page(1).state == Shown::Ready);  // the network is back: the others came along
    }

    TEST_CASE("a chapter that failed can be tried again") {
        Paged r;
        r.error = "offline";
        r.open(1, 3);
        CHECK(r.model.state() == ui::ReaderModel::State::Failed);
        CHECK(r.model.error().code == "offline");
        r.error.clear();
        r.model.retry();
        r.settle();
        CHECK(r.model.position() == 3);
    }

    TEST_CASE("held sideways, a double page is two halves, the right one first") {
        Paged r;
        r.wide = {"1/1"};
        r.model.setScreen({720, 1280}, core::ReaderOrientation::PortraitLeft);
        r.open(1, 0);
        r.model.step(1);
        CHECK(r.model.split());
        CHECK(r.model.halfSide() == Side::Right);
        r.model.step(1);
        CHECK(r.model.position() == 1);
        CHECK(r.model.halfSide() == Side::Left);
        r.model.step(1);
        CHECK(r.model.position() == 2);
        r.model.step(-1);
        CHECK(r.model.halfSide() == Side::Left);
        r.model.setScreen({1280, 720}, core::ReaderOrientation::Landscape);
        CHECK_FALSE(r.model.split());
    }

    TEST_CASE("a double page that is turned or enlarged is one page, and sharp enough for its size") {
        for (const auto direction : {core::ReadingDirection::RightToLeft, core::ReadingDirection::LeftToRight}) {
            Paged r(direction);
            r.wide = {"1/3"};
            r.model.setScreen({720, 1280}, core::ReaderOrientation::PortraitLeft);
            r.model.setSpreadSplit(core::SpreadSplit::Never);
            r.open(1, 3);
            const auto size = [&r] { return r.model.shownImage()->size(); };
            const int whole = size().width;
            CHECK(whole <= 720);
            r.model.setSpreadSplit(core::SpreadSplit::TurnLeft);
            r.settle();
            CHECK(r.model.look().turned == -1);
            CHECK_FALSE(r.model.split());
            CHECK(size().width > whole);
            CHECK(size().height <= 720);  // which is the screen's width
            const int turned = size().width;
            r.model.setSpreadSplit(core::SpreadSplit::Enlarge);
            r.settle();
            CHECK(r.model.look().enlarged);
            CHECK(size().width >= turned);
            r.model.step(1);
            CHECK(r.model.position() == 4);
            CHECK_FALSE(r.model.look().enlarged);
            CHECK_FALSE(r.model.cameBack());
            r.model.step(-1);
            CHECK(r.model.position() == 3);
            CHECK(r.model.cameBack());
        }
    }

    TEST_CASE("two pages side by side: the cover alone, then two at a time, and a double page alone") {
        Paged r;
        r.wide = {"1/5"};
        r.model.setTwoPages(true);
        r.open(1, 0);
        CHECK(r.model.partner() == -1);
        r.model.step(1);
        r.settle();
        CHECK(r.model.position() == 1);
        CHECK(r.model.partner() == 2);
        REQUIRE(r.model.ready());
        CHECK(r.model.shownPartner() == r.model.page(2).image);
        // Zoomed, both are decoded again.
        r.model.setPageZoom(2);
        r.settle();
        CHECK(r.model.shownImage() != r.model.page(1).image);
        CHECK(r.model.shownPartner() != r.model.page(2).image);
        r.model.step(1);
        r.settle();
        CHECK(r.model.position() == 3);
        CHECK(r.model.partner() == 4);
        r.model.step(1);
        r.settle();
        CHECK(r.model.position() == 5);
        CHECK(r.model.partner() == -1);  // a double page
        r.model.step(-1);
        CHECK(r.model.position() == 3);
        r.model.step(1);
        r.model.step(1);
        r.settle();
        CHECK(r.model.position() == 6);
        r.model.step(1);
        r.settle();
        CHECK(r.model.position() == 8);
        CHECK(r.model.partner() == 9);
        CHECK(r.saved.back().finished);  // the last page is on the screen
        r.model.step(1);
        CHECK_FALSE(r.model.onPage());
        r.model.step(-1);
        CHECK(r.model.position() == 8);
        // Not when the console is held sideways, nor when one of them is broken.
        r.model.setScreen({720, 1280}, core::ReaderOrientation::PortraitLeft);
        CHECK(r.model.partner() == -1);
        r.model.setScreen({1280, 720}, core::ReaderOrientation::Landscape);
        r.settle();
        r.model.goTo(1);
        r.settle();
        CHECK(r.model.partner() == 2);
    }

    TEST_CASE("two pages side by side: one that fails leaves the other to be read") {
        Paged r;
        r.broken = {"1/4"};
        r.model.setTwoPages(true);
        r.open(1, 3);
        CHECK(r.model.partner() == -1);
        CHECK(r.model.ready());
        r.model.step(1);
        CHECK(r.model.position() == 4);
    }

    TEST_CASE("nothing happens after it is gone") {
        World w;
        {
            ui::ReaderModel model(w, w.loader, core::ReadingDirection::LeftToRight, core::PageFit::Width, Paged::options(w));
            model.open(1, 0);
        }
        w.settle();
        CHECK(w.fetched.empty());
    }
}

TEST_SUITE("strip") {
    TEST_CASE("it opens at its page, scrolls into the next chapter and saves both") {
        Strip s;
        s.model.open(1, 8);
        s.settle();
        CHECK(s.model.page() == 8);
        CHECK(s.model.chaptersHeld() == std::vector<std::int64_t>{1, 2});
        for (int i = 0; i < 40 && s.model.chapter().id == 1; ++i) {
            s.model.scrollBy(300);
            s.settle();
        }
        CHECK(s.model.chapter().id == 2);
        CHECK(s.facts[1].read);
        CHECK(s.model.page() == 0);
        // At most three chapters: the one read and its neighbours.
        for (int i = 0; i < 200 && s.model.chapter().id == 2; ++i) {
            s.model.scrollBy(300);
            s.settle();
        }
        CHECK(s.model.chapter().id == 3);
        CHECK(s.model.chaptersHeld() == std::vector<std::int64_t>{1, 2, 3});
        CHECK(s.model.pagesHeld() < 12);
    }

    TEST_CASE("the menu goes to the chapter beside, which is where it was left, and this one isn't read by it") {
        Strip s;
        s.facts[1].lastPage = 3;
        s.model.open(2, 5);
        CHECK_FALSE(s.model.openBeside(1));  // not known yet
        s.settle();
        CHECK(s.model.openBeside(-1));
        CHECK(s.model.chapter().name == "Chapter 1");  // while it loads
        CHECK(s.model.page() == -1);
        s.settle();
        CHECK(s.model.page() == 3);
        CHECK(s.model.previousChapter() == nullptr);
        CHECK_FALSE(s.facts[2].read);
        CHECK(s.model.openBeside(1));
        s.settle();
        CHECK(s.model.chapter().id == 2);
        CHECK(s.model.page() == 5);
        CHECK_FALSE(s.facts[1].read);
    }

    TEST_CASE("a page that was asked for is the one that is read, also when it is short") {
        Strip s;
        for (int i = 0; i < 10; ++i) s.wide.insert("1/" + std::to_string(i));
        s.model.open(1, 0);
        s.settle();
        for (const int page : {4, 5, 4, 7, 9, 0}) {
            s.model.goTo(page);
            s.settle();
            CHECK(s.model.page() == page);
        }
    }

    TEST_CASE("without a band between, a chapter's pages follow the last one's, unless some are missing") {
        for (const int skipped : {0, 2}) {
            Strip s;
            s.facts[2].skipped = skipped;
            s.model.setBetween(false);
            s.model.open(1, 8);
            s.settle();
            const auto& strip = s.model.layout();
            CHECK((strip.itemTop(strip.find(2, 0)) == strip.itemBottom(strip.find(1, 9))) == (skipped == 0));
            CHECK(strip.item(strip.size() - 1).height > 0);  // the end still says so
            for (int i = 0; i < 40 && s.model.chapter().id == 1; ++i) {
                s.model.scrollBy(300);
                s.settle();
            }
            CHECK(s.model.chapter().id == 2);
            CHECK(s.facts[1].read);
            for (int i = 0; i < 9; ++i) {
                s.model.scrollBy(-300);
                s.settle();
            }
            CHECK(s.model.chapter().id == 1);
            s.model.setBetween(true);
            s.settle();
            CHECK(strip.itemTop(strip.find(2, 0)) > strip.itemBottom(strip.find(1, 9)));
        }
    }

    TEST_CASE("what comes above the screen doesn't move what is on it") {
        Strip s;
        s.model.open(2, 0);
        s.settle();
        CHECK(s.model.chaptersHeld() == std::vector<std::int64_t>{1, 2});
        CHECK(s.model.chapter().id == 2);
        CHECK(s.model.page() == 0);
        s.model.goTo(7);
        s.settle();
        CHECK(s.model.page() == 7);
    }

    TEST_CASE("a page that failed is tried again") {
        Strip s;
        s.broken = {"1/0"};
        s.model.open(1, 0);
        s.settle();
        s.broken.clear();
        s.model.retryNearest();
        s.settle();
        CHECK(s.model.pageAt(1).state == Shown::Ready);
    }

    TEST_CASE("with gaps, there is one after each page but the last, also between chapters without a band") {
        Strip s;
        s.model.open(1, 8);
        s.settle();
        const auto& strip = s.model.layout();
        const auto height = [&](int page) { return strip.item(strip.find(1, page)).height; };
        const double before = height(8);
        CHECK(s.model.pictureHeight(strip.find(1, 8)) == before);
        s.model.setGaps(true);
        s.settle();
        CHECK(s.model.page() == 8);
        CHECK(height(8) == before + core::kStripGap);
        CHECK(s.model.pictureHeight(strip.find(1, 8)) == before);
        CHECK(height(9) == before);  // the band follows
        s.model.setBetween(false);
        s.settle();
        const int band = strip.find(2, 0) - 1;
        CHECK(strip.item(band).height == core::kStripGap);
        CHECK(s.model.pictureHeight(band) == 0);  // nothing to read there
        s.model.setStripWidth(core::StripWidth::Full);
        s.settle();
        CHECK(strip.item(band).height == core::kStripGap);
        s.model.setGaps(false);
        s.settle();
        CHECK(strip.item(band).height == 0);
        CHECK(height(8) == doctest::Approx(before * 2));
        CHECK(s.model.page() == 8);
    }

    TEST_CASE("empty sides are cut off alike for the chapter, and what was seen stays") {
        Strip s;
        for (int i = 0; i < 10; ++i) s.own["1/" + std::to_string(i)] = bordered(1000, 168, 88);
        s.own["1/6"] = bordered(1000, 400, 400);     // nothing on it
        s.own["1/7"] = bordered(1000, 88, 88, 300);  // wider, and its empty top stays
        s.model.setCrop(true);
        s.model.open(1, 0);
        s.settle();
        const auto& strip = s.model.layout();
        const auto cut = [&](int page) { return s.model.cutAt(strip.find(1, page)); };
        CHECK(cut(0) == core::StripCut{0.2, 0, 0.7, 1});
        CHECK(strip.item(strip.find(1, 0)).height == doctest::Approx(640 * 1000 / 560.0));
        CHECK(strip.item(strip.find(1, 9)).height == doctest::Approx(640 * 1000 / 560.0));  // most likely
        // As sharp as its size asks for, once it stands still.
        s.model.sharpenOnScreen();
        s.settle();
        CHECK(s.model.shownImage(strip.find(1, 0))->size().width == 800);
        const int reads = static_cast<int>(s.fetched.size());
        s.model.sharpenOnScreen();
        s.settle();
        CHECK(static_cast<int>(s.fetched.size()) == reads);  // not again and again
        // Down to the wide page. Nothing on the screen moves but by the scrolling.
        for (int i = 0; i < 400 && s.model.page() < 8; ++i) {
            const auto [first, last] = strip.overlapping(strip.top(), strip.bottom());
            std::map<int, std::pair<double, double>> was;
            for (int item = first; item < last; ++item) {
                if (s.model.pageAt(item).state == Shown::Ready) was[item] = {strip.itemTop(item) - strip.top(), strip.item(item).height};
            }
            const double moved = s.model.scrollBy(50);
            s.settle();
            for (const auto& [item, place] : was) {
                CHECK(strip.itemTop(item) - strip.top() == doctest::Approx(place.first - moved));
                CHECK(strip.item(item).height == place.second);
            }
        }
        REQUIRE(s.model.page() == 8);
        CHECK(cut(0) == core::StripCut{0.2, 0, 0.7, 1});
        CHECK(cut(7) == core::StripCut{0.1, 0, 0.8, 1});
        CHECK(cut(8) == cut(7));
        CHECK(s.model.pageAt(strip.find(1, 8)).image->size().width == 800);  // asked for like that at once
        s.model.setCrop(false);
        s.settle();
        CHECK(s.model.page() == 8);
        CHECK(cut(8).whole());
        CHECK(strip.item(strip.find(1, 8)).height == doctest::Approx(800));
    }

    TEST_CASE("a page above that loses its borders doesn't move what is read") {
        Strip s;
        for (int i = 0; i < 10; ++i) s.own["1/" + std::to_string(i)] = bordered(300, 168, 168);
        s.model.setCrop(true);
        s.model.open(1, 5);
        for (int i = 0; i < 2000 && s.model.pageAt(s.model.layout().find(1, 5)).state != Shown::Ready; ++i) s.settle();
        const auto& strip = s.model.layout();
        CHECK(s.model.page() == 5);
        CHECK(strip.top() == doctest::Approx(strip.itemTop(strip.find(1, 5))));
        CHECK(s.model.cutAt(strip.find(1, 4)).width == doctest::Approx(0.6));
    }

    TEST_CASE("with gaps, each page loses its own borders, at all sides") {
        Strip s;
        s.own["1/0"] = bordered(1000, 168, 88, 210, 110);
        s.own["1/1"] = bordered(1000, 0, 0);
        s.model.setGaps(true);
        s.model.setCrop(true);
        s.model.open(1, 0);
        s.settle();
        const auto& strip = s.model.layout();
        const core::StripCut cut = s.model.cutAt(strip.find(1, 0));
        CHECK(cut.top == doctest::Approx(0.205).epsilon(0.02));
        CHECK(cut.left == doctest::Approx(0.205).epsilon(0.02));
        CHECK(cut.height == doctest::Approx(0.69).epsilon(0.02));
        CHECK(s.model.pictureHeight(strip.find(1, 0)) == doctest::Approx(640 / 0.69 / 0.8 * 0.69).epsilon(0.02));
        CHECK(s.model.cutAt(strip.find(1, 1)).whole());
    }
}
