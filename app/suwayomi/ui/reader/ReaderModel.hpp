#pragma once

#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "core/AppConfig.hpp"
#include "core/ReaderMath.hpp"
#include "core/RuntimeProfile.hpp"
#include "image/ImageLoader.hpp"
#include "net/CancelToken.hpp"
#include "ui/reader/Backend.hpp"

// The paged reader's state: the chapter's pages, the position (a page, or the screens before the first and after the last page),
// the direction and fit, the pages loaded around the position (everything outside is cancelled and let go), the next chapter's
// first pages near the end of a chapter, the page on screen decoded again for its zoom, and double pages as two halves.
// Without borealis, so that tests can run it. From suwayomi-nx; the chapters come from our core.
namespace snx::ui {

// What the reader needs from the profile and the config.
struct ReaderOptions {
    core::ImageSize screen{1280, 720};  // the screen in real pixels: pages decode for it (core::decodeBoxFor)
    int prefetchBehind = 1;             // RuntimeProfile::prefetchBehind
    int prefetchAhead = 3;              // RuntimeProfile::prefetchAhead
    int pagesAheadOnCard = 0;           // RuntimeProfile::pagesAheadOnCard
    int nextChapterPages = 2;           // RuntimeProfile::nextChapterPrefetchPages
    bool backgroundPrefetch = true;     // RuntimeProfile::backgroundPrefetch: the next chapter's pages near the end
    float maxZoom = 4.0f;               // RuntimeProfile::maxZoom (WP-13)
    float maxDecodeScale = 2.0f;        // RuntimeProfile::maxDecodeScale: the zoomed decode's cap (core::zoomDecodeBox)
    bool between = true;                // ours: always a page between two chapters
    bool twoPages = false;              // ours: two pages side by side, held as a landscape
    core::SpreadSplit spreadSplit = core::SpreadSplit::Portrait;  // ReaderSettings::splitSpreads (WP-13c)
    // Milliseconds on a steady clock, for the progress timing (the app: appClockMs). Required.
    std::function<std::int64_t()> clock;
};
// Everything above except screen and clock.
ReaderOptions readerOptionsFrom(const core::RuntimeProfile& profile, const core::ReaderSettings& reader);

// One page of the opened chapter.
struct ReaderPage {
    enum class State {
        Waiting,  // not asked for: outside the window, or prefetching is paused (memory is low)
        Loading,
        Ready,
        Failed,  // error says why; retryPage() tries again, and so does coming back to it from outside the window.
                 // A page that failed because the server didn't answer (offline, timeout) also loads again when it is
                 // turned to, and as soon as another page of the chapter arrives (WP-12: the server may be back)
    };
    State state = State::Waiting;
    image::ImagePtr image;  // Ready
    image::ImageError error;
    // Ready, and decoding again at the doubled box: a spread that shows as two halves (WP-13c; a page is known to be a
    // spread only once decoded). `image`, the smaller decode, shows meanwhile.
    bool reloading = false;
};

class ReaderModel {
  public:
    enum class State {
        Loading,  // the chapter's page list is on its way
        Ready,
        Failed,   // the page list didn't come: error() says why; retry()
    };

    // `backend` and `images` must outlive the model.
    ReaderModel(Backend& backend, image::ImageLoader& images, core::ReadingDirection direction, core::PageFit fit,
                ReaderOptions options);
    // Cancels every load. Progress that isn't saved yet still is.
    ~ReaderModel();

    ReaderModel(const ReaderModel&) = delete;
    ReaderModel& operator=(const ReaderModel&) = delete;

    // Called after every change (through the deliver threads: the main thread in the app).
    void setListener(std::function<void()> listener);

    // Opens chapter `chapterId` at page index `page` (kept inside the chapter). Only once; later chapters open by step().
    void open(std::int64_t chapterId, int page);
    void retry();      // after Failed: the page list again
    void retryPage();  // the page on screen failed: loads it again
    // WP-13b: the reader switched to the webtoon strip. Every load stops and the pages are let go; progress not saved yet
    // goes out now. The model then shows nothing (Loading) until reopen().
    void park();
    // Opens chapter `chapterId` at page `page` again (back from the strip; also after park()).
    void reopen(std::int64_t chapterId, int page);

    // One step: +1 = next, -1 = previous. Past the "next chapter" screen it opens the next chapter (where it was left, or at
    // the start if it is read); before the "previous chapter" screen the previous chapter at its last page. False when there
    // is no chapter that way or the page list isn't there (loading, failed).
    // A split spread (WP-13c) takes two steps: from its first half a step forward shows its second half (the same page). A
    // step back onto a spread lands on its last half, also on one not decoded yet (once it turns out to be a spread).
    bool step(int delta);
    // A key, tap or swipe toward `side`: step(core::pageStep(side, direction())).
    bool turn(core::Side side);

    void goTo(int page);  // a page of this chapter
    // Ours: the next chapter (+1) or the previous one (-1) at once, where it was left. This one doesn't count as read by it.
    bool openBeside(int by);

    // Ours: without this, a step from one chapter into the next leaves out the page between, when that chapter is there and none
    // is missing in between.
    void setBetween(bool always);

    // Ours: two pages side by side, when the screen is wide and the fit is the whole page. The first page is a cover and stands
    // alone, as do double pages. A step then takes both.
    void setTwoPages(bool on);
    // The page beside the one on screen, -1 when it stands alone. It may still be loading: ready() tells.
    int partner() const;
    // What belongs on the screen is there.
    bool ready() const;

    void setDirection(core::ReadingDirection direction);
    void setFit(core::PageFit fit);  // the pages load again, decoded for the new fit
    void reload() { decodeAgain(); }  // ours: the loader gives other pictures now
    // The screen pages decode for, in real pixels (WP-22: turned to portrait, docked), and the orientation in effect (WP-13c:
    // it decides with the setting whether spreads split). If that changes the decode box, the pages load again, like setFit.
    // A spread that starts to split shows its first half.
    void setScreen(core::ImageSize screen, core::ReaderOrientation orientation);
    // "Split spreads" (WP-13c). The spreads known so far load again at their new box.
    void setSpreadSplit(core::SpreadSplit mode);
    core::SpreadSplit spreadSplit() const { return options_.spreadSplit; }
    // The page on screen shows as two halves (it is a spread, decoded, and the setting splits it in this orientation).
    bool split() const;
    // The half on screen while split(): 0 = the first in reading order, 1 = the second. 0 otherwise.
    int half() const { return split() ? half_ : 0; }
    // The side of the image the view draws: the half on screen, or nothing (the whole page).
    std::optional<core::Side> halfSide() const;
    // Ours: how the page on screen is shown (its fit, turned, enlarged).
    core::PageLook look() const;
    // The page on screen was reached by going back.
    bool cameBack() const { return half_ == 1; }

    // WP-13: the reader's zoom of the page on screen has settled (no change for a moment, the fingers lifted). Above the fit
    // it decodes that page again at a bigger box (core::zoomDecodeBox: the zoom's bucket, capped), at Reader priority, so
    // the zoomed page is sharp; the fit's image stays on screen until it arrives. Back at the fit (or a box no bigger than
    // the fit's), the sharper image is let go. Only the page on screen: a turn cancels it (set it again for the new page).
    void setPageZoom(float zoom);
    // The image to draw for the page on screen: the sharper decode once it is there, else the page's own (fit) image.
    // nullptr when the page isn't ready.
    image::ImagePtr shownImage() const;
    image::ImagePtr shownPartner() const;  // the same for partner()
    // The box the page on screen wants for the zoom it was last given (setPageZoom; the fit's box at zoom 1).
    core::ImageSize wantedBox() const;
    // The box a page wants at `zoom` (the fit's box at zoom 1): what "sharp" is measured against, for the zoom on screen.
    core::ImageSize boxForZoom(float zoom) const;
    // A zoomed decode is on its way (for tests and the idle check).
    bool zoomLoading() const { return zoom_.loading; }

    void onFrame();  // once per frame: saves the progress when it's due
    void saveNow();  // HOME, sleep, closing

    State state() const { return state_; }
    const ReaderError& error() const { return error_; }
    const Chapter& chapter() const { return chapter_; }
    const Chapter* nextChapter() const { return after_ ? &*after_ : nullptr; }
    const Chapter* previousChapter() const { return before_ ? &*before_ : nullptr; }
    int pageCount() const { return static_cast<int>(slots_.size()); }
    // -1 = the "previous chapter" screen, pageCount() = the "next chapter" screen, else the page on screen.
    int position() const { return position_; }
    bool onPage() const { return position_ >= 0 && position_ < pageCount(); }
    const ReaderPage& page(int index) const;  // a page of the opened chapter (a Waiting one for a wrong index)
    const ReaderPage& current() const { return page(position_); }
    core::ReadingDirection direction() const { return direction_; }
    core::PageFit fit() const { return fit_; }
    // What pages decode at for the fit. A spread that splits decodes twice as wide (core::splitDecodeBox).
    core::ImageSize pageBox() const;
    // The next chapter's page list came already (its first pages are loading or loaded): for tests.
    bool nextChapterReady() const { return next_.has_value() && next_->listReady; }

  private:
    struct Slot {
        ReaderPage page;
        std::string url;  // Backend::pageName
        bool fresh = false;  // asked for again after a failure: not from the card
        net::CancelToken cancel;
        core::ImageSize source;  // likewise
        bool spread = false;  // known once decoded (WP-13c); kept when the page is let go, so it loads at its box at once
    };
    // The next chapter, fetched near the end of this one.
    struct Prefetched {
        std::int64_t chapterId = 0;
        bool listReady = false;
        ChapterPages list;
        std::vector<Slot> slots;
    };
    // Where a chapter opens once its page list is there.
    struct Start {
        enum class Kind { Page, Resume, Last } kind = Kind::Page;
        int page = 0;
    };
    // The page on screen decoded again for its zoom (WP-13), for one half of a split spread (WP-13c).
    struct ZoomLoad {
        std::int64_t chapterId = 0;
        int index = -1;
        int half = 0;
        float zoom = 1;          // as last set (setPageZoom)
        core::ImageSize box;     // the zoomed box; {0, 0} = none (the fit)
        image::ImagePtr image;   // once it is there
        image::ImagePtr partner; // the page beside it
        bool loading = false;
        net::CancelToken cancel;
    };

    void dropZoom();
    bool pairing() const;
    bool isSpread(int index) const { return slots_[static_cast<std::size_t>(index)].spread; }
    void noteProgress();
    void loadZoomed(int index);
    bool zoomIsForScreen() const;  // zoom_ belongs to the page (and half) on screen
    bool splitting() const;        // spreads split now (the setting and the orientation)
    core::ImageSize boxFor(const Slot& slot) const;
    core::ImageSize boxAt(core::ImageSize source, float zoom, bool split) const;
    void learnShape(Slot& slot) const;
    void sharpenSpread(Slot& slot, std::int64_t chapterId, int index, net::Priority priority);
    void setSpreadBoxes();
    void load(std::int64_t chapterId, Start start);
    void leaveChapter();
    void showList(const ChapterPages& list, std::vector<Slot> ready, Start start);
    std::vector<Slot> makeSlots(const ChapterPages& list) const;
    void arrive();
    void updateWindow();
    void startLoad(Slot& slot, std::int64_t chapterId, int index, net::Priority priority);
    void onLoaded(std::int64_t chapterId, int index, const image::ImageResult& result);
    void reloadNetworkFailures();
    void requestNext();
    void requestPrevious();
    bool straightOn(int by) const;
    void onNextPages(std::int64_t chapterId, const ChapterPages& list, const ReaderError& error);
    void resetSlot(Slot& slot);
    void decodeAgain();
    void changed();

    Backend& backend_;
    image::ImageLoader& images_;
    core::ReadingDirection direction_;
    core::PageFit fit_;
    ReaderOptions options_;
    std::function<void()> listener_;
    ProgressKeeper progress_;

    bool opened_ = false;
    State state_ = State::Loading;
    ReaderError error_;
    Chapter chapter_;
    std::optional<Chapter> before_;
    std::optional<Chapter> after_;
    Start start_;  // how the chapter under way opens (for retry)
    net::CancelToken listCancel_;
    std::vector<Slot> slots_;
    int position_ = 0;
    // The half of a split spread on screen (0 first, 1 second in reading order). Set by every step even when the page isn't
    // known to be a spread yet: a step back sets 1, so a spread found once decoded shows its last half.
    int half_ = 0;
    core::ReaderOrientation orientation_ = core::ReaderOrientation::Landscape;
    std::optional<Prefetched> next_;
    // Ours: the previous chapter's list, near the start of this one, when the page between is left out.
    std::optional<ChapterPages> previousList_;
    std::int64_t previousAsked_ = 0;
    net::CancelToken previousCancel_;
    net::CancelToken nextCancel_;
    ZoomLoad zoom_;
};

}  // namespace snx::ui
