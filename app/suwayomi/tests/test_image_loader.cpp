// Our image loader: one fetch for everyone who waits, the most urgent first, and nothing for a screen that is gone.
#include <algorithm>
#include <chrono>
#include <thread>

#include "Fixtures.hpp"
#include "image/ImageLoader.hpp"

using namespace snx;
using image::ImageKind;

namespace {

struct FakeFetcher : image::Fetcher {
    struct Asked {
        std::uint64_t id;
        std::string url;
        bool fresh;
        std::function<void(Answer)> done;
    };
    std::vector<Asked> asked;
    std::vector<std::string> cancelled;
    std::uint64_t next = 1;

    std::uint64_t fetch(const std::string& url, bool fresh, std::function<void(Answer)> done) override {
        asked.push_back({next, url, fresh, std::move(done)});
        return next++;
    }
    void cancel(std::uint64_t id) override {
        const auto found = std::find_if(asked.begin(), asked.end(), [id](const Asked& a) { return a.id == id; });
        REQUIRE(found != asked.end());
        cancelled.push_back(found->url);
        asked.erase(found);
    }
    void give(std::size_t i, Answer answer) {
        Asked a = std::move(asked.at(i));
        asked.erase(asked.begin() + static_cast<long>(i));
        a.done(std::move(answer));
    }
    std::vector<std::string> urls() const {
        std::vector<std::string> all;
        for (const Asked& a : asked) all.push_back(a.url);
        return all;
    }
};

struct Kit {
    FakeFetcher fetcher;
    image::ImageLoader loader{fetcher, core::RuntimeProfile{}};
    std::string page = readFixture("images/alpha-p1.jpg");
    std::vector<std::string> log;

    net::CancelToken load(const std::string& url, net::Priority priority = net::Priority::Reader, core::ImageSize box = {100, 0},
                          ImageKind kind = ImageKind::Page, bool fresh = false) {
        net::CancelToken token;
        loader.load({url, box, priority, kind, fresh}, token, [this, url](const image::ImageResult& r) {
            log.push_back(url + (r.ok() ? " " + std::to_string(r.value()->size().width) : " " + r.error().message));
        });
        return token;
    }
    void settle() {
        for (int i = 0; i < 2000 && (i < 3 || !loader.idle()); ++i) {
            loader.poll();
            if (!fetcher.asked.empty() && i > 3) break;
            std::this_thread::sleep_for(std::chrono::milliseconds(1));
        }
        loader.poll();
    }
};

using Strings = std::vector<std::string>;

}  // namespace

TEST_SUITE("loader") {
    TEST_CASE("without color: pages, not covers, and beside those that have it") {
        Kit k;
        k.page = readFixture("images/beta-spread.png");
        const auto get = [&](ImageKind kind) {
            image::ImagePtr got;
            k.loader.load({"a", {100, 0}, net::Priority::Reader, kind}, {}, [&](const image::ImageResult& r) { got = r.value(); });
            k.loader.poll();
            if (!k.fetcher.asked.empty()) k.fetcher.give(0, {k.page, "", ""});
            k.settle();
            REQUIRE(got);
            return got;
        };
        const auto colored = [](const image::ImagePtr& image) {
            for (int i = 0; i < image->size().width * image->size().height; ++i) {
                const std::uint8_t* p = image->pixels() + i * 4;
                if (p[0] != p[1] || p[1] != p[2]) return true;
            }
            return false;
        };
        CHECK(colored(get(ImageKind::Page)));
        k.loader.setGray(true);
        const image::ImagePtr gray = get(ImageKind::Page);
        CHECK(gray->gray());
        CHECK_FALSE(colored(gray));
        CHECK(get(ImageKind::Page) == gray);  // from memory
        CHECK(colored(get(ImageKind::Cover)));
        k.loader.setGray(false);
        CHECK(colored(get(ImageKind::Page)));
        CHECK(k.loader.counts().fetched == 3);
    }

    TEST_CASE("one fetch for all who want the same page, each in its size, and then from memory") {
        Kit k;
        k.load("a");
        k.load("a", net::Priority::Prefetch, {50, 0});
        k.loader.poll();
        CHECK(k.fetcher.urls() == Strings{"a"});
        CHECK(k.log.empty());
        k.fetcher.give(0, {k.page, "", ""});
        k.load("a");  // while it is decoded
        k.settle();
        CHECK(k.log == Strings{"a 100", "a 50", "a 100"});
        k.load("a");
        k.settle();
        CHECK(k.log.size() == 4);
        CHECK(k.loader.counts().fetched == 1);
        CHECK(k.loader.cached("a", {100, 0}, ImageKind::Page) != nullptr);
        CHECK(k.loader.cached("a", {101, 0}, ImageKind::Page) == nullptr);
        k.loader.clearMemory();
        CHECK(k.loader.bytes() == 0);
    }

    TEST_CASE("the page on screen goes before pages for later") {
        Kit k;
        for (const char* url : {"1", "2", "3", "4"}) k.load(url, net::Priority::Prefetch);
        k.loader.poll();
        CHECK(k.fetcher.urls() == Strings{"1", "2"});
        k.load("now", net::Priority::Reader);
        k.load("4", net::Priority::Interactive);
        k.fetcher.give(0, {k.page, "", ""});
        k.loader.poll();
        CHECK(k.fetcher.urls() == Strings{"2", "4"});
        k.fetcher.give(0, {k.page, "", ""});
        k.loader.poll();
        CHECK(k.fetcher.urls() == Strings{"4", "now"});
        // Covers have their own places.
        k.load("cover", net::Priority::Prefetch, {50, 0}, ImageKind::Cover);
        k.loader.poll();
        CHECK(k.fetcher.urls() == Strings{"4", "now", "cover"});
    }

    TEST_CASE("a screen that is gone hears nothing, and its fetches stop") {
        Kit k;
        const auto one = k.load("a");
        const auto two = k.load("b");
        k.load("b");
        k.loader.poll();
        one.cancel();
        two.cancel();
        k.loader.poll();
        CHECK(k.fetcher.cancelled == Strings{"a"});
        k.fetcher.give(0, {k.page, "", ""});
        k.settle();
        CHECK(k.log == Strings{"b 100"});
        const auto late = k.load("b");
        late.cancel();  // between the answer and its delivery
        k.settle();
        CHECK(k.log.size() == 1);
    }

    TEST_CASE("errors, and a second try that asks for a new file") {
        Kit k;
        k.load("a");
        k.loader.poll();
        k.fetcher.give(0, {"", "timeout", ""});
        k.settle();
        k.load("a");
        k.loader.poll();
        k.fetcher.give(0, {readFixture("images/broken-corrupt.jpg").substr(0, 90), "", ""});
        k.settle();
        k.load("a");
        k.loader.poll();
        k.fetcher.give(0, {"<html>", "", ""});
        k.settle();
        CHECK(k.log == Strings{"a timeout", "a corrupt", "a unsupported"});
        k.load("a");
        k.loader.poll();
        CHECK_FALSE(k.fetcher.asked.at(0).fresh);
        k.load("a", net::Priority::Reader, {100, 0}, ImageKind::Page, true);
        k.loader.poll();
        CHECK(k.fetcher.cancelled == Strings{"a"});
        CHECK(k.fetcher.asked.at(0).fresh);
        k.fetcher.give(0, {k.page, "", ""});
        k.settle();
        CHECK(k.log.size() == 5);
        CHECK(k.log.back() == "a 100");
    }

    TEST_CASE("closing while everything is under way") {
        for (int i = 0; i < 20; ++i) {
            Kit k;
            k.load("a");
            k.load("b");
            k.load("c");
            k.loader.poll();
            k.fetcher.give(0, {k.page, "", ""});
        }
    }

    TEST_CASE("any damage to a file is an error or a picture, never a crash") {
        for (const char* name : {"alpha-cmyk.jpg", "small.gif", "small-interlaced.gif", "grey16.png", "lossless.webp", "broken-tiny.jpg"}) {
            const std::string good = readFixture(std::string("images/") + name);
            unsigned random = 1;
            for (int i = 0; i < 400; ++i) {
                std::string bad = good;
                for (int k = 0; k <= i % 5; ++k) {
                    random = random * 1103515245u + 12345u;
                    bad[(random >> 8) % bad.size()] = static_cast<char>(random >> 24);
                }
                if (i % 7 == 0) bad.resize((random >> 4) % bad.size());
                const image::DecodeLimits limits{4096, 16 * core::kMiB};
                for (const core::ImageSize box : {core::ImageSize{0, 0}, core::ImageSize{97, 0}}) {
                    const auto result = image::decodeImage(bad, box, limits, net::CancelToken());
                    if (result.ok()) CHECK(result.value().pixels.size() == core::rgbaBytes(result.value().size));
                }
            }
        }
    }
}
