#pragma once

#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "core/AppConfig.hpp"
#include "core/RuntimeProfile.hpp"
#include "core/StripMath.hpp"
#include "image/ImageLoader.hpp"
#include "net/CancelToken.hpp"
#include "ui/reader/Backend.hpp"
#include "ui/reader/ReaderModel.hpp"  // ReaderPage

// The webtoon reader's state (WP-13b): one long vertical strip of pages (core::StripLayout) that holds the chapter being read
// and, once the screen nears an end, its neighbours (at most three chapters; joining a fourth cuts the farthest out), with a
// band between two chapters and at both ends. Where you are is the page under the screen's middle line: its chapter is the
// chapter being read, and its progress is saved (read once
// its last page's bottom is on screen). The pages near the screen (RuntimeProfile::stripScreensBehind / Ahead) decode at the
// strip's width; the others are let go. A page arriving above the screen never moves what you see (the layout's anchor).
// Zoom (WP-13d): zoomed by z the screen shows its height / z strip units; once the zoom and the strip have settled, the pages
// on screen decode again sharper for it (sharpenOnScreen), and a page that leaves the screen lets that decode go.
// Without borealis, so it is unit-tested (FakeHttpClient and a real ImageLoader). StripCanvas draws it; ReaderActivity hosts it.
namespace snx::ui {

// What the strip needs from the profile and the config.
struct StripOptions {
    core::ImageSize units{1280, 720};   // the reader's screen in view units (portrait: 720 x 1280): the strip's layout
    core::ImageSize screen{1280, 720};  // the same in real pixels (docked: 1920 x 1080): pages decode for it
    core::ReaderOrientation orientation = core::ReaderOrientation::Landscape;  // in effect (docked is landscape)
    core::StripWidth width = core::StripWidth::Half;                           // ReaderSettings::stripWidth
    bool between = true;       // ours: always a band between two chapters
    bool gaps = false;         // ours: core::kStripGap between two pages
    bool crop = false;         // ours: empty borders are cut off (see setCrop)
    double screensBehind = 1;  // RuntimeProfile::stripScreensBehind
    double screensAhead = 3;   // RuntimeProfile::stripScreensAhead
    int pagesAheadOnCard = 0;  // RuntimeProfile::pagesAheadOnCard
    float maxZoom = 4;         // RuntimeProfile::maxZoom (WP-13d)
    float maxDecodeScale = 4;  // RuntimeProfile::maxDecodeScale: the sharper decode's cap (core::stripZoomDecodeBox)
    int zoomPages = 2;         // RuntimeProfile::stripZoomPages: at most this many pages on screen decode sharper
    // Milliseconds on a steady clock (the app: appClockMs). Required.
    std::function<std::int64_t()> clock;
};
// Everything above except units, screen, orientation and clock.
StripOptions stripOptionsFrom(const core::RuntimeProfile& profile, const core::ReaderSettings& reader);

// A band of the strip: the chapters above and below it (0 = none: the strip's very start or end), and, for the strip's first
// or last band, the neighbouring chapter's page list it waits for.
struct StripBand {
    std::int64_t above = 0;  // chapter ids
    std::int64_t below = 0;
    enum class Edge { None, Loading, Failed } edge = Edge::None;
    ReaderError error;  // Failed: why (a tap or X retries)
};

class StripModel {
  public:
    enum class State {
        Loading,  // the opened chapter's page list is on its way
        Ready,
        Failed,   // it didn't come: error() says why; retry()
    };
    // `backend` and `images` must outlive the model.
    StripModel(Backend& backend, image::ImageLoader& images, StripOptions options);
    // Cancels every load. Progress that isn't saved yet still is.
    ~StripModel();

    StripModel(const StripModel&) = delete;
    StripModel& operator=(const StripModel&) = delete;

    // Called after every change other than a plain scroll (loads, the page or chapter under the middle line, the layout).
    void setListener(std::function<void()> listener);

    // Opens chapter `chapterId` at page `page` (kept inside the chapter). Only once; the neighbours join by scrolling.
    void open(std::int64_t chapterId, int page);
    // A page of the chapter being read: its top, or its middle if it is so short that another page would be under the middle line.
    void goTo(int page);
    // Ours: the next chapter (+1) or the previous one (-1) at once, where it was left. This one doesn't count as read by it.
    bool openBeside(int by);
    // The chapters beside the one being read, nullptr: none, or not known yet.
    const Chapter* nextChapter() const;
    const Chapter* previousChapter() const;
    void retry();  // after Failed: the page list again
    // A failed page, or the strip's end band whose chapter list failed, at layout item `item`: loads it again. False if
    // there is nothing to retry there.
    bool retryItem(int item);
    // X: the failed page on screen nearest the middle line, else a failed end band on screen. False if none.
    bool retryNearest();

    // Scrolling (strip units, + = down the strip). Returns how far it moved (kept within the strip).
    double scrollBy(double dy);
    double scrollTo(double top);

    // The reader's screen (view units and real pixels) and the orientation in effect (WP-22): the strip's width, the bands
    // and the decode box follow; the place under the middle line stays.
    void setScreen(core::ImageSize units, core::ImageSize screen, core::ReaderOrientation orientation);
    void setStripWidth(core::StripWidth width);
    void reload();  // ours: the loader gives other pictures now
    void setBetween(bool always);  // ours: without, the band stays only where chapters are missing
    // Ours: with gaps, each page is a picture of its own. Without, they are parts of one.
    void setGaps(bool on);
    bool gaps() const { return options_.gaps; }
    // Ours: cuts off empty borders. With gaps at all four sides of each page. Without only left and right, and the same for the
    // whole chapter, as far as its pages are known: a page that was on the screen stays as it was, so nothing in sight changes.
    void setCrop(bool on);
    core::StripCut cutAt(int item) const;       // the part of a page that is shown
    double pictureHeight(int item) const;       // an item's height without the gap below it. 0: a band that isn't shown
    core::StripWidth stripWidthSetting() const { return options_.width; }
    core::ImageSize units() const { return options_.units; }  // the reader's screen in view units

    // Once per frame: sends the progress when it's due.
    void onFrame();
    void saveNow();  // everything not saved yet, now (HOME, sleep)
    State state() const { return state_; }
    const ReaderError& error() const { return error_; }

    // The strip.
    const core::StripLayout& layout() const { return layout_; }
    double stripWidth() const;                  // in view units
    core::ImageSize decodeBox() const;          // what strip pages decode at (real pixels)
    const ReaderPage& pageAt(int item) const;   // a page item's page (a Waiting one for a band or a wrong index)
    StripBand band(int item) const;             // a band item's chapters ({} for a page)
    const Chapter* chapterById(std::int64_t id) const;  // one in the strip or next to it, else nullptr
    std::vector<std::int64_t> chaptersHeld() const;      // the chapters in the strip, top to bottom
    int pagesHeld() const;                      // pages decoded and held (Ready)
    // The image to draw for a page item: its sharper decode once it is there (WP-13d), else its own; nullptr while it loads.
    image::ImagePtr shownImage(int item) const;

    // Where you are: the chapter being read (the one under the middle line last), its page under the line and the spot.
    const Chapter& chapter() const;
    int page() const { return page_; }      // -1 before the strip is ready
    double spot() const { return spot_; }   // 0 .. 1
    int pageCount() const;                  // the chapter being read's pages

    // --- Zoom (WP-13d) ---
    // The zoom on screen (1 = the strip at its width): the screen shows units.height / zoom strip units. Not saved: a new
    // screen (rotating, docking) or strip width goes back to 1.
    float zoom() const { return zoom_; }
    float maxZoom() const { return options_.maxZoom; }
    // The zoom and the strip y at the screen's top at once (a zoom around a point, a pinch): the zoom kept within 1..maxZoom,
    // the top within the strip.
    void setView(float zoom, double top);
    // The zoom and the strip have settled (the activity waits 150 ms, D48): the pages on screen (core::stripSharpPages, at
    // most zoomPages) decode again at the zoom's box (core::stripZoomDecodeBox) at Reader priority, unless the decode they
    // have already has the detail it wants (a webtoon strip 720 .. 1080 wide has none to give above about 1.1 .. 1.5 x: the
    // "no sharper" rule, WP-13c). A sharper decode stays drawn until the next one is there. At zoom 1 every sharper decode
    // goes, and so does that of a page no longer among the pages on screen. Calling it again changes nothing (cheap).
    void sharpenOnScreen();
    // The box a page wants at the zoom on screen (its own box at zoom 1): what "sharp" is measured against (test events).
    core::ImageSize zoomBox() const;
    core::ImageSize sharpBox(int item) const;  // ours: the same for a page with its borders cut off
    bool sharpLoading() const;  // a sharper decode is on its way (the idle check)
    int sharpHeld() const;      // pages with a sharper decode now

  private:
    struct Slot {
        ReaderPage page;
        std::string url;     // Backend::pageName
        bool fresh = false;  // asked for again after a failure: not from the card
        net::CancelToken cancel;
        std::optional<core::ImageSize> source;  // known once decoded; kept when let go, so the height stays
        // Ours, kept like it: the borders found, the part shown, and whether it was on the screen like that.
        std::optional<core::StripSides> sides;
        core::StripCut content;
        core::StripCut cut;
        bool seen = false;
        // WP-13d: the page decoded again for the zoom (only pages on screen), the box asked for, and that load.
        image::ImagePtr sharp;
        core::ImageSize sharpBox;
        bool sharpLoading = false;
        net::CancelToken sharpCancel;
    };
    // One chapter in the strip.
    struct Part {
        Chapter chapter;
        std::optional<Chapter> previous;
        std::optional<Chapter> next;
        std::vector<Slot> slots;
        std::optional<core::ImageSize> shape;  // the last decoded page's source size: the estimate for pages not known yet
        core::StripCut cut;  // ours: and the part of it that was shown
    };
    // A neighbouring chapter's page list, asked for when the window nears that end of the strip.
    struct Edge {
        std::int64_t chapterId = 0;  // 0: none asked for
        bool loading = false;
        bool failed = false;
        ReaderError error;
        net::CancelToken cancel;
    };

    void load(std::int64_t chapterId, int page);  // kWhereLeft: where it was left, or the start if it is read
    void onOpened(int page, const ChapterPages& list);
    Part makePart(const ChapterPages& list) const;
    std::vector<core::StripItem> itemsFor(const Part& part) const;
    double heightFor(const Part& part, const Slot& slot) const;
    void requestEdge(bool below);
    void onEdge(bool below, std::int64_t chapterId, const ChapterPages& list, const ReaderError& error);
    void join(bool below, Part part);
    void cutFarthest();
    void arrived(Part& part, int index, image::ImagePtr image);
    void refreshHeight(Part& part, int index);
    void fitCuts(Part& part);  // what the pages not seen yet show
    void fitAllCuts();
    void noteSeen();
    core::StripItem bandItem() const;
    double bandHeight(int k) const;  // of band k
    void fitBands(bool alsoOnScreen = false);
    int firstItem(std::size_t part) const;  // part k's first page item (k + 1 + the pages above)
    int bandIndexOf(int item) const;        // band k (above part k), -1 if the item isn't a band
    void update();          // the reading chapter, the progress, the window and the ends, after any change
    bool followMiddle();    // the reading chapter and page from the middle line; true if they changed
    bool partRead(const Part& part) const;
    void updateWindow();
    void startLoad(Part& part, int index, net::Priority priority);
    void onLoaded(std::int64_t chapterId, int index, const image::ImageResult& result);
    void reloadNetworkFailures();
    void resetSlot(Slot& slot);
    bool dropSharp(Slot& slot);  // true if it had one (or one on its way)
    void dropSharpOffScreen();
    void requestSharp(Part& part, int index, core::ImageSize box);
    void relayout();        // every height again (the width, the screen, the estimates)
    void decodeAgain();     // every page again, at the new decode box
    Part* partOf(std::int64_t chapterId);
    const Part* partOf(std::int64_t chapterId) const;
    const Slot* slotAt(int item) const;
    void changed();

    Backend& backend_;
    image::ImageLoader& images_;
    StripOptions options_;
    std::function<void()> listener_;
    ProgressKeeper progress_;

    bool opened_ = false;
    State state_ = State::Loading;
    ReaderError error_;
    std::int64_t openChapter_ = 0;  // for retry
    int openPage_ = 0;
    Chapter opening_;  // its name while it loads
    static constexpr int kWhereLeft = -1;
    net::CancelToken listCancel_;

    std::vector<Part> parts_;  // the chapters in the strip, top to bottom (in reading order)
    core::StripLayout layout_;
    Edge above_;
    Edge below_;
    std::int64_t readingId_ = 0;  // the chapter being read
    int page_ = -1;
    double spot_ = 0;
    float zoom_ = 1;  // WP-13d
    bool updating_ = false;                     // update() runs (a join from a synchronous answer waits for it)
    bool again_ = false;                        // ... and something asked for it meanwhile
    bool moved_ = false;                        // the reading chapter or page changed since the last changed()
};

}  // namespace snx::ui
