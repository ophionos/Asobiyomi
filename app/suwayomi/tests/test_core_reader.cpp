// core's paged-reader rules (WP-11): turning by side and direction, tap zones, swipes, fit sizes and decode boxes, where a page
// sits and how far it moves, the prefetch window, the progress sync timing, and the per-manga reader settings in config.json.

#include <string>
#include <vector>

#include <doctest/doctest.h>

#include "core/AppConfig.hpp"
#include "core/ReaderMath.hpp"
#include "core/RuntimeProfile.hpp"

using namespace snx::core;

namespace {

bool near(PointF a, PointF b) {
    return a.x == doctest::Approx(b.x) && a.y == doctest::Approx(b.y);
}

}  // namespace

TEST_SUITE("core") {
    TEST_CASE("ReaderMath: a side turns forward or back depending on the reading direction") {
        CHECK(pageStep(Side::Right, ReadingDirection::LeftToRight) == 1);
        CHECK(pageStep(Side::Left, ReadingDirection::LeftToRight) == -1);
        CHECK(pageStep(Side::Left, ReadingDirection::RightToLeft) == 1);  // mirrored
        CHECK(pageStep(Side::Right, ReadingDirection::RightToLeft) == -1);
        CHECK(pageStep(Side::Right, ReadingDirection::Vertical) == 1);  // like left to right until WP-13
    }

    // What a tap does in nine places, row by row: the middles of thirds of the screen.
    std::string zones(TapRules rules, SizeF screen) {
        std::string all;
        for (int row = 0; row < 3; ++row) {
            for (int column = 0; column < 3; ++column) {
                const PointF at{screen.width * (2 * column + 1) / 6, screen.height * (2 * row + 1) / 6};
                all += "MBOLR"[static_cast<int>(tapZone(rules, at, screen))];
            }
            all += row < 2 ? " " : "";
        }
        return all;
    }

    TEST_CASE("where a tap lands, in each layout, held sideways and upright") {
        for (const SizeF screen : {SizeF{1280, 720}, SizeF{720, 1280}}) {
            const auto page = [&](TapLayout layout, TapSwap swap = TapSwap::None) { return zones({layout, swap, false}, screen); };
            const auto strip = [&](TapLayout layout, TapSwap swap = TapSwap::None) { return zones({layout, swap, true}, screen); };
            CHECK(page(TapLayout::Standard) == "LMR LMR LMR");
            CHECK(strip(TapLayout::Standard) == "BBB MMM OOO");
            CHECK(page(TapLayout::LShape) == "BBB BMO OOO");
            CHECK(strip(TapLayout::LShape) == "BBB BMO OOO");
            CHECK(page(TapLayout::Reader) == "MMM BOO BOO");
            CHECK(page(TapLayout::Edges) == "OMO OMO OBO");
            CHECK(page(TapLayout::Sides) == "LMR LMR LMR");
            CHECK(strip(TapLayout::Sides) == "BMO BMO BMO");
            CHECK(page(TapLayout::Off) == "MMM MMM MMM");
            // With the sides swapped.
            CHECK(page(TapLayout::Standard, TapSwap::Sideways) == "RML RML RML");
            CHECK(page(TapLayout::Standard, TapSwap::UpDown) == "LMR LMR LMR");
            CHECK(strip(TapLayout::Standard, TapSwap::UpDown) == "OOO MMM BBB");
            CHECK(page(TapLayout::LShape, TapSwap::Sideways) == "BBB OMB OOO");
            CHECK(page(TapLayout::LShape, TapSwap::UpDown) == "OOO BMO BBB");
            CHECK(page(TapLayout::LShape, TapSwap::Both) == "OOO OMB BBB");
            CHECK(page(TapLayout::Reader, TapSwap::Sideways) == "MMM OOB OOB");
            CHECK(page(TapLayout::Edges, TapSwap::UpDown) == "OBO OMO OMO");
        }
    }

    TEST_CASE("a side turns with the reading direction, going on does not") {
        CHECK(tapStep(TapZone::Left, ReadingDirection::RightToLeft) == 1);
        CHECK(tapStep(TapZone::Left, ReadingDirection::LeftToRight) == -1);
        CHECK(tapStep(TapZone::Right, ReadingDirection::RightToLeft) == -1);
        CHECK(tapStep(TapZone::Right, ReadingDirection::LeftToRight) == 1);
        for (const auto direction : {ReadingDirection::RightToLeft, ReadingDirection::LeftToRight}) {
            CHECK(tapStep(TapZone::On, direction) == 1);
            CHECK(tapStep(TapZone::Back, direction) == -1);
            CHECK(tapStep(TapZone::Menu, direction) == 0);
        }
    }

    TEST_CASE("the usual zones are the outer 30 %, of a strip above and below") {
        const SizeF screen{1280, 720};
        const auto page = [&](float x) { return tapZone({}, {x, 360}, screen); };
        CHECK(page(380) == TapZone::Left);
        CHECK(page(388) == TapZone::Menu);
        CHECK(page(892) == TapZone::Menu);
        CHECK(page(900) == TapZone::Right);
        const auto strip = [&](float y) { return tapZone({TapLayout::Standard, TapSwap::None, true}, {640, y}, screen); };
        CHECK(strip(215) == TapZone::Back);
        CHECK(strip(217) == TapZone::Menu);
        CHECK(strip(503) == TapZone::Menu);
        CHECK(strip(505) == TapZone::On);
        CHECK(tapZone({}, {10, 10}, {0, 0}) == TapZone::Menu);
    }

    TEST_CASE("ReaderMath: a swipe turns only when long enough and mostly sideways") {
        CHECK(swipeSide(-200, 10, 80) == Side::Right);  // finger to the left: show what's on the right
        CHECK(swipeSide(200, -30, 80) == Side::Left);
        CHECK_FALSE(swipeSide(60, 0, 80).has_value());     // too short: a tap or a nudge
        CHECK_FALSE(swipeSide(150, 120, 80).has_value());  // too diagonal
        CHECK_FALSE(swipeSide(10, 300, 80).has_value());   // up/down scrolls the page
    }

    TEST_CASE("ReaderMath: a quick touch that slid a little is still a tap") {
        CHECK(isTap(-20, 4, 120, 40, 300));   // a quick finger
        CHECK(isTap(0, 40, 300, 40, 300));    // right at both limits
        CHECK_FALSE(isTap(30, 30, 120, 40, 300));  // 42 units: a short drag
        CHECK_FALSE(isTap(10, 0, 301, 40, 300));   // held too long: a slow nudge of the page
    }

    TEST_CASE("ReaderMath: fit sizes for a manga page, a spread and a webtoon strip on 1280 x 720") {
        const SizeF screen{1280, 720};
        const SizeF page = fitPage({1000, 1500}, screen, PageFit::Screen);
        CHECK(page.width == doctest::Approx(480));
        CHECK(page.height == doctest::Approx(720));
        const SizeF wide = fitPage({1000, 1500}, screen, PageFit::Width);
        CHECK(wide.width == doctest::Approx(1280));
        CHECK(wide.height == doctest::Approx(1920));
        const SizeF tall = fitPage({1000, 1500}, screen, PageFit::Height);
        CHECK(tall.height == doctest::Approx(720));
        const SizeF original = fitPage({1000, 1500}, screen, PageFit::Original);
        CHECK(original.width == doctest::Approx(1000));
        const SizeF spread = fitPage({2000, 1500}, screen, PageFit::Screen);
        CHECK(spread.width == doctest::Approx(960));
        CHECK(spread.height == doctest::Approx(720));
        const SizeF panorama = fitPage({3000, 1000}, screen, PageFit::Height);
        CHECK(panorama.width == doctest::Approx(2160));  // wider than the screen: it can be moved sideways
        const SizeF strip = fitPage({800, 12000}, screen, PageFit::Width);
        CHECK(strip.height == doctest::Approx(19200));
        CHECK(fitPage({0, 10}, screen, PageFit::Screen).width == 0);
        CHECK(fitPage({10, 10}, {0, 0}, PageFit::Screen).height == 0);
    }

    TEST_CASE("ReaderMath: decode boxes follow the fit") {
        const ImageSize screen{1280, 720};
        CHECK(decodeBoxFor(PageFit::Screen, screen) == ImageSize{1280, 720});
        CHECK(decodeBoxFor(PageFit::Width, screen) == ImageSize{1280, 0});
        CHECK(decodeBoxFor(PageFit::Height, screen) == ImageSize{0, 720});
        CHECK(decodeBoxFor(PageFit::Original, screen) == ImageSize{0, 0});
    }

    TEST_CASE("ReaderMath: spreads are more than 1.2 times as wide as tall") {
        CHECK(isSpread({2000, 1500}));
        CHECK_FALSE(isSpread({1000, 1500}));
        CHECK_FALSE(isSpread({1200, 1000}));
        CHECK(isSpread({1201, 1000}));
        CHECK_FALSE(isSpread({0, 0}));
    }

    TEST_CASE("ReaderMath: a page is centred where it fits and can't move past its edges") {
        const SizeF screen{1280, 720};
        const SizeF small{480, 720};
        CHECK(near(clampPosition({-500, 300}, small, screen), {400, 0}));
        const SizeF tall{1280, 1920};
        CHECK(near(clampPosition({0, 100}, tall, screen), {0, 0}));
        CHECK(near(clampPosition({0, -5000}, tall, screen), {0, -1200}));
        CHECK(near(clampPosition({0, -600}, tall, screen), {0, -600}));
        const SizeF wide{2160, 720};
        CHECK(near(clampPosition({-2000, 0}, wide, screen), {-880, 0}));
    }

    TEST_CASE("ReaderMath: pages start at the top, sideways at the reading direction's start") {
        const SizeF screen{1280, 720};
        const SizeF wide{2160, 1000};
        CHECK(near(startPosition(wide, screen, ReadingDirection::LeftToRight), {0, 0}));
        CHECK(near(startPosition(wide, screen, ReadingDirection::RightToLeft), {-880, 0}));
        CHECK(near(startPosition({480, 720}, screen, ReadingDirection::RightToLeft), {400, 0}));
    }

    TEST_CASE("ReaderMath: canMoveToward says whether more of the page lies beyond a side") {
        const SizeF screen{1280, 720};
        const SizeF wide{2160, 720};
        CHECK(canMoveToward({0, 0}, wide, screen, Side::Right));
        CHECK_FALSE(canMoveToward({0, 0}, wide, screen, Side::Left));
        CHECK(canMoveToward({-880, 0}, wide, screen, Side::Left));
        CHECK_FALSE(canMoveToward({-880, 0}, wide, screen, Side::Right));
        CHECK(canMoveToward({-400, 0}, wide, screen, Side::Left));
        CHECK(canMoveToward({-400, 0}, wide, screen, Side::Right));
        CHECK_FALSE(canMoveToward({400, 0}, {480, 720}, screen, Side::Right));  // fits: never
    }

    TEST_CASE("ReaderMath: the prefetch window, current first, then ahead, then behind") {
        CHECK(prefetchOrder(4, 10, 1, 3) == std::vector<int>{4, 5, 6, 7, 3});
        CHECK(prefetchOrder(0, 10, 1, 3) == std::vector<int>{0, 1, 2, 3});
        CHECK(prefetchOrder(8, 10, 1, 3) == std::vector<int>{8, 9, 7});
        CHECK(prefetchOrder(0, 1, 1, 3) == std::vector<int>{0});
        CHECK(prefetchOrder(3, 10, 0, 0) == std::vector<int>{3});  // safe mode: prefetch off
        CHECK(prefetchOrder(0, 0, 1, 3).empty());
        CHECK(nearChapterEnd(7, 10, 3));
        CHECK_FALSE(nearChapterEnd(6, 10, 3));
        CHECK(nearChapterEnd(9, 10, 1));
        CHECK_FALSE(nearChapterEnd(9, 10, 0));
    }

    TEST_CASE("ReaderMath: where a large page starts") {
        const auto rtl = ReadingDirection::RightToLeft, ltr = ReadingDirection::LeftToRight;
        const SizeF page{2000, 720}, screen{1280, 720};
        for (const auto direction : {rtl, ltr}) {
            const float side = direction == rtl ? -720.0f : 0.0f;
            CHECK(startPosition(page, screen, direction).x == side);
            CHECK(startPosition(page, screen, direction, PageStart::Left).x == 0);
            CHECK(startPosition(page, screen, direction, PageStart::Right).x == -720);
            CHECK(startPosition(page, screen, direction, PageStart::Middle).x == -360);
            CHECK(startPosition(page, screen, direction, PageStart::Direction, true).x == -720 - side);
        }
        CHECK(startPosition({1280, 1000}, screen, rtl, PageStart::Direction, true).y == -280);
        CHECK(startPosition({500, 720}, screen, rtl, PageStart::Left).x == 390);  // it fits: in the middle
        // Going on leads away from there.
        CHECK(onwardArrow(1, page, screen, rtl, PageStart::Direction) == Arrow::Left);
        CHECK(onwardArrow(-1, page, screen, rtl, PageStart::Direction) == Arrow::Right);
        CHECK(onwardArrow(1, page, screen, ltr, PageStart::Direction) == Arrow::Right);
        CHECK(onwardArrow(1, page, screen, rtl, PageStart::Left) == Arrow::Right);
        CHECK(onwardArrow(1, page, screen, ltr, PageStart::Right) == Arrow::Left);
        CHECK(onwardArrow(1, {1280, 1000}, screen, rtl, PageStart::Direction) == Arrow::Down);
    }

    TEST_CASE("ReaderMath: one thing happens to a double page, and nothing to any other") {
        const auto upright = ReaderOrientation::PortraitLeft, wide = ReaderOrientation::Landscape;
        const ImageSize spread{1400, 1000}, page{700, 1000}, tall{720, 1280}, flat{1280, 720};
        CHECK(pageLook(SpreadSplit::TurnLeft, upright, PageFit::Screen, spread, tall).turned == -1);
        CHECK(pageLook(SpreadSplit::TurnRight, upright, PageFit::Width, spread, tall).turned == 1);
        CHECK(pageLook(SpreadSplit::TurnRight, wide, PageFit::Screen, spread, flat).turned == 0);
        CHECK(pageLook(SpreadSplit::TurnRight, upright, PageFit::Screen, page, tall).turned == 0);
        CHECK(pageLook(SpreadSplit::Enlarge, upright, PageFit::Screen, spread, tall).fit == PageFit::Height);
        CHECK(pageLook(SpreadSplit::Enlarge, wide, PageFit::Screen, spread, flat).fit == PageFit::Width);
        CHECK(pageLook(SpreadSplit::Enlarge, wide, PageFit::Screen, spread, flat).enlarged);
        CHECK_FALSE(pageLook(SpreadSplit::Enlarge, wide, PageFit::Original, spread, flat).enlarged);
        CHECK_FALSE(pageLook(SpreadSplit::Enlarge, wide, PageFit::Screen, page, flat).enlarged);
    }

    TEST_CASE("ReaderMath: the slider runs from right to left in such a manga") {
        const auto rtl = ReadingDirection::RightToLeft, ltr = ReadingDirection::LeftToRight;
        for (int page = 0; page < 57; ++page) {
            CHECK(sliderPage(sliderShare(page, 57, rtl), 57, rtl) == page);
            CHECK(sliderPage(sliderShare(page, 57, ltr), 57, ltr) == page);
        }
        CHECK(sliderPage(0, 10, rtl) == 9);
        CHECK(sliderPage(0, 10, ltr) == 0);
        CHECK(sliderPage(-3, 10, ltr) == 0);
        CHECK(sliderPage(7, 10, ltr) == 9);
        CHECK(sliderPage(0.5f, 1, rtl) == 0);
        CHECK(sliderShare(12, 10, ltr) == 1);
    }

    TEST_CASE("ReaderMath: orientation in effect, quick rotate, the reader's screen") {
        CHECK(effectiveOrientation(ReaderOrientation::PortraitLeft, true) == ReaderOrientation::PortraitLeft);
        CHECK(effectiveOrientation(ReaderOrientation::PortraitLeft, false) == ReaderOrientation::Landscape);  // docked
        CHECK(quickRotate(ReaderOrientation::Landscape, ReaderOrientation::PortraitRight) == ReaderOrientation::PortraitRight);
        CHECK(quickRotate(ReaderOrientation::Landscape, ReaderOrientation::Landscape) == ReaderOrientation::PortraitLeft);
        CHECK(quickRotate(ReaderOrientation::PortraitLeft, ReaderOrientation::PortraitLeft) == ReaderOrientation::Landscape);
        CHECK(quickRotate(ReaderOrientation::PortraitRight, ReaderOrientation::PortraitLeft) == ReaderOrientation::Landscape);
        const SizeF portrait = readerScreen(ReaderOrientation::PortraitRight, SizeF{1280, 720});
        CHECK(portrait.width == 720);
        CHECK(portrait.height == 1280);
        CHECK(readerScreen(ReaderOrientation::Landscape, SizeF{1280, 720}).width == 1280);
        CHECK(readerScreen(ReaderOrientation::PortraitLeft, ImageSize{1920, 1080}) == ImageSize{1080, 1920});
        CHECK(readerScreen(ReaderOrientation::Landscape, ImageSize{1280, 720}) == ImageSize{1280, 720});
    }

    TEST_CASE("ReaderMath: points and moves between the real screen and the reader's, both portrait ways") {
        const SizeF screen{1280, 720};
        // Turned left: the reader's top-left corner is the real top-right one, its bottom-left the real top-left.
        CHECK(near(readerToScreen(ReaderOrientation::PortraitLeft, {0, 0}, screen), {1280, 0}));
        CHECK(near(readerToScreen(ReaderOrientation::PortraitLeft, {0, 1280}, screen), {0, 0}));
        CHECK(near(readerToScreen(ReaderOrientation::PortraitLeft, {720, 0}, screen), {1280, 720}));
        // Turned right: the reader's top-left corner is the real bottom-left one.
        CHECK(near(readerToScreen(ReaderOrientation::PortraitRight, {0, 0}, screen), {0, 720}));
        CHECK(near(readerToScreen(ReaderOrientation::PortraitRight, {720, 0}, screen), {0, 0}));
        CHECK(near(readerToScreen(ReaderOrientation::PortraitRight, {720, 1280}, screen), {1280, 0}));
        CHECK(near(readerToScreen(ReaderOrientation::Landscape, {100, 200}, screen), {100, 200}));
        // And back, for a few points.
        for (const ReaderOrientation o :
             {ReaderOrientation::Landscape, ReaderOrientation::PortraitLeft, ReaderOrientation::PortraitRight}) {
            for (const PointF p : {PointF{0, 0}, PointF{100, 900}, PointF{719, 1279}, PointF{360, 640}}) {
                CHECK(near(screenToReader(o, readerToScreen(o, p, screen), screen), p));
            }
        }
        // The middle stays the middle.
        CHECK(near(screenToReader(ReaderOrientation::PortraitLeft, {640, 360}, screen), {360, 640}));
        // A move: turned left, the finger going to the real left goes down the reader's screen.
        CHECK(near(screenMoveToReader(ReaderOrientation::PortraitLeft, {-200, 0}), {0, 200}));
        CHECK(near(screenMoveToReader(ReaderOrientation::PortraitLeft, {0, 300}), {300, 0}));
        CHECK(near(screenMoveToReader(ReaderOrientation::PortraitRight, {-200, 0}), {0, -200}));
        CHECK(near(screenMoveToReader(ReaderOrientation::PortraitRight, {0, 300}), {-300, 0}));
        CHECK(near(screenMoveToReader(ReaderOrientation::Landscape, {5, 6}), {5, 6}));
        // A move equals the difference of its mapped end points.
        const PointF a{300, 100};
        const PointF b{500, 400};
        for (const ReaderOrientation o : {ReaderOrientation::PortraitLeft, ReaderOrientation::PortraitRight}) {
            const PointF ra = screenToReader(o, a, screen);
            const PointF rb = screenToReader(o, b, screen);
            CHECK(near(screenMoveToReader(o, {b.x - a.x, b.y - a.y}), {rb.x - ra.x, rb.y - ra.y}));
        }
        // The transform is the one readerToScreen uses (NanoVG gets these numbers).
        const Transform t = readerTransform(ReaderOrientation::PortraitLeft, screen);
        CHECK(t.e == 1280);
        CHECK(t.c == -1);
    }

    TEST_CASE("ReaderMath: the D-pad turns with the screen") {
        CHECK(readerArrow(ReaderOrientation::Landscape, Arrow::Right) == Arrow::Right);
        CHECK(readerArrow(ReaderOrientation::Landscape, Arrow::Up) == Arrow::Up);
        // Turned left: the D-pad's right button points up, its up button to the left.
        CHECK(readerArrow(ReaderOrientation::PortraitLeft, Arrow::Right) == Arrow::Up);
        CHECK(readerArrow(ReaderOrientation::PortraitLeft, Arrow::Up) == Arrow::Left);
        CHECK(readerArrow(ReaderOrientation::PortraitLeft, Arrow::Left) == Arrow::Down);
        CHECK(readerArrow(ReaderOrientation::PortraitLeft, Arrow::Down) == Arrow::Right);
        // Turned right: the right button points down, the up button to the right.
        CHECK(readerArrow(ReaderOrientation::PortraitRight, Arrow::Right) == Arrow::Down);
        CHECK(readerArrow(ReaderOrientation::PortraitRight, Arrow::Up) == Arrow::Right);
        CHECK(readerArrow(ReaderOrientation::PortraitRight, Arrow::Left) == Arrow::Up);
        CHECK(readerArrow(ReaderOrientation::PortraitRight, Arrow::Down) == Arrow::Left);
    }

    TEST_CASE("ReaderMath: fits and decode boxes on the portrait screen") {
        const SizeF portrait = readerScreen(ReaderOrientation::PortraitLeft, SizeF{1280, 720});
        // A typical page (1 : 1.45) fills the width: 720 x 1044, about twice the area of 497 x 720 in landscape.
        const SizeF page = fitPage({1000, 1450}, portrait, PageFit::Screen);
        CHECK(page.width == doctest::Approx(720));
        CHECK(page.height == doctest::Approx(1044));
        const SizeF landscape = fitPage({1000, 1450}, {1280, 720}, PageFit::Screen);
        CHECK(page.width * page.height > 2 * landscape.width * landscape.height);
        // A spread is shown whole, so small: 720 x 540.
        const SizeF spread = fitPage({2000, 1500}, portrait, PageFit::Screen);
        CHECK(spread.width == doctest::Approx(720));
        CHECK(spread.height == doctest::Approx(540));
        CHECK(near(startPosition(spread, portrait, ReadingDirection::RightToLeft), {0, 370}));
        // Fit to width: taller than the screen, it moves up and down.
        const SizeF wide = fitPage({1000, 2000}, portrait, PageFit::Width);
        CHECK(wide.height == doctest::Approx(1440));
        CHECK(near(clampPosition({0, -9000}, wide, portrait), {0, -160}));
        // Pages decode at their portrait size.
        const ImageSize real = readerScreen(ReaderOrientation::PortraitRight, ImageSize{1280, 720});
        CHECK(decodeBoxFor(PageFit::Screen, real) == ImageSize{720, 1280});
        CHECK(decodeBoxFor(PageFit::Width, real) == ImageSize{720, 0});
        CHECK(fitInside({1000, 1450}, decodeBoxFor(PageFit::Screen, real)) == ImageSize{720, 1044});
    }
}
