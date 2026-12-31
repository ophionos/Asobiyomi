#include "ui/reader/ReaderModel.hpp"

#include <algorithm>
#include <set>
#include <utility>

namespace snx::ui {

namespace {

// The page failed because the server didn't answer, not because it answered with something broken: worth asking again
// once the server may be back.
bool failedForNetwork(const ReaderPage& page) {
    return page.state == ReaderPage::State::Failed &&
           (page.error.kind == image::ImageErrorKind::Network || page.error.kind == image::ImageErrorKind::Timeout);
}

}  // namespace

ReaderOptions readerOptionsFrom(const core::RuntimeProfile& profile, const core::ReaderSettings& reader) {
    ReaderOptions options;
    options.prefetchBehind = profile.prefetchBehind;
    options.prefetchAhead = profile.prefetchAhead;
    options.pagesAheadOnCard = profile.pagesAheadOnCard;
    options.nextChapterPages = profile.nextChapterPrefetchPages;
    options.backgroundPrefetch = profile.backgroundPrefetch;
    options.maxZoom = profile.maxZoom;
    options.maxDecodeScale = profile.maxDecodeScale;
    options.spreadSplit = reader.splitSpreads;
    options.twoPages = reader.twoPages;
    options.between = reader.between;
    return options;
}

ReaderModel::ReaderModel(Backend& backend, image::ImageLoader& images, core::ReadingDirection direction, core::PageFit fit,
                         ReaderOptions options)
    : backend_(backend), images_(images), direction_(direction), fit_(fit), options_(std::move(options)),
      progress_(backend, options_.clock) {}

ReaderModel::~ReaderModel() {
    listCancel_.cancel();
    nextCancel_.cancel();
    previousCancel_.cancel();
    zoom_.cancel.cancel();
    for (Slot& slot : slots_) {
        slot.cancel.cancel();
    }
    if (next_) {
        for (Slot& slot : next_->slots) {
            slot.cancel.cancel();
        }
    }
}

void ReaderModel::setListener(std::function<void()> listener) {
    listener_ = std::move(listener);
}

void ReaderModel::changed() {
    if (listener_) {
        listener_();
    }
}

const ReaderPage& ReaderModel::page(int index) const {
    static const ReaderPage kNone;
    if (index < 0 || index >= pageCount()) {
        return kNone;
    }
    return slots_[static_cast<std::size_t>(index)].page;
}

core::ImageSize ReaderModel::pageBox() const {
    return core::decodeBoxFor(fit_, options_.screen);
}

bool ReaderModel::splitting() const {
    return core::splitsSpread(options_.spreadSplit, orientation_, true);
}

core::ImageSize ReaderModel::boxFor(const Slot& slot) const {
    // A spread known to split decodes twice as wide, so each half has the pixels a page would (WP-13c).
    return boxAt(slot.source, 1, slot.spread && splitting());
}

core::ImageSize ReaderModel::boxAt(core::ImageSize source, float zoom, bool split) const {
    core::ImageSize screen = options_.screen;
    core::PageLook look = core::pageLook(options_.spreadSplit, orientation_, fit_, source, screen);
    if (look.turned != 0) {
        look.fit = core::turnedFit(look.fit);
        std::swap(screen.width, screen.height);
    }
    return core::zoomDecodeBox(look.fit, screen, zoom, options_.maxZoom, options_.maxDecodeScale, split);
}

core::PageLook ReaderModel::look() const {
    const image::ImagePtr& image = current().image;
    return core::pageLook(options_.spreadSplit, orientation_, fit_, image ? image->sourceSize() : core::ImageSize{}, options_.screen);
}

void ReaderModel::learnShape(Slot& slot) const {
    slot.source = slot.page.image->sourceSize();
    slot.spread = core::isSpread(slot.source);
}

bool ReaderModel::split() const {
    if (!onPage()) {
        return false;
    }
    const ReaderPage& page = current();
    return page.state == ReaderPage::State::Ready && page.image &&
           core::splitsSpread(options_.spreadSplit, orientation_, core::isSpread(page.image->sourceSize()));
}

std::optional<core::Side> ReaderModel::halfSide() const {
    if (!split()) {
        return std::nullopt;
    }
    return core::spreadHalfSide(half_, direction_);
}

void ReaderModel::open(std::int64_t chapterId, int page) {
    if (opened_) {
        return;
    }
    opened_ = true;
    load(chapterId, Start{Start::Kind::Page, page});
}

void ReaderModel::retry() {
    if (state_ == State::Failed) {
        load(chapter_.id, start_);
    }
}

void ReaderModel::park() {
    leaveChapter();
    backend_.ahead(chapter_.id, 0, 0);
    nextCancel_.cancel();
    if (next_) {
        for (Slot& slot : next_->slots) {
            slot.cancel.cancel();
        }
        next_.reset();
    }
    opened_ = true;
    state_ = State::Loading;
    changed();
}

void ReaderModel::reopen(std::int64_t chapterId, int page) {
    opened_ = true;
    load(chapterId, Start{Start::Kind::Page, page});
    changed();
}

void ReaderModel::retryPage() {
    if (state_ != State::Ready || !onPage()) {
        return;
    }
    Slot& slot = slots_[static_cast<std::size_t>(position_)];
    if (slot.page.state != ReaderPage::State::Failed) {
        return;
    }
    resetSlot(slot);
    slot.fresh = true;
    startLoad(slot, chapter_.id, position_, net::Priority::Reader);
    changed();
}

void ReaderModel::leaveChapter() {
    previousCancel_.cancel();
    previousAsked_ = 0;
    dropZoom();
    listCancel_.cancel();
    for (Slot& slot : slots_) {
        slot.cancel.cancel();
    }
    slots_.clear();
    progress_.leave();
}

void ReaderModel::load(std::int64_t chapterId, Start start) {
    leaveChapter();
    // Its name, for the messages while it loads.
    if (after_ && after_->id == chapterId) {
        chapter_ = Chapter(*after_);
    } else if (before_ && before_->id == chapterId) {
        chapter_ = Chapter(*before_);
    } else if (chapter_.id != chapterId) {
        chapter_ = Chapter{};
        chapter_.id = chapterId;
    }
    before_.reset();
    after_.reset();
    start_ = start;
    position_ = 0;
    error_ = ReaderError{};

    // The next chapter's list may be here already (fetched near the end of the last one): no request, no wait.
    if (next_ && next_->chapterId == chapterId && next_->listReady) {
        Prefetched prefetched = std::move(*next_);
        next_.reset();
        previousList_.reset();
        showList(prefetched.list, std::move(prefetched.slots), start);
        return;
    }
    nextCancel_.cancel();
    if (next_) {
        for (Slot& slot : next_->slots) {
            slot.cancel.cancel();
        }
        next_.reset();
    }
    if (const auto list = std::exchange(previousList_, std::nullopt); list && list->chapter.id == chapterId) {
        showList(*list, makeSlots(*list), start);
        return;
    }

    state_ = State::Loading;
    listCancel_ = net::CancelToken();
    const net::CancelToken token = listCancel_;
    backend_.pages(chapterId, token, [this, token, start](const ChapterPages& list, const ReaderError& error) {
        if (token.cancelled()) {
            return;
        }
        if (!error.code.empty()) {
            state_ = State::Failed;
            error_ = error;
            changed();
            return;
        }
        showList(list, makeSlots(list), start);
    });
}

std::vector<ReaderModel::Slot> ReaderModel::makeSlots(const ChapterPages& list) const {
    std::vector<Slot> slots(static_cast<std::size_t>(std::max(0, list.count)));
    for (std::size_t i = 0; i < slots.size(); ++i) {
        slots[i].url = backend_.pageName(list.chapter.id, static_cast<int>(i));
    }
    return slots;
}

void ReaderModel::showList(const ChapterPages& list, std::vector<Slot> ready, Start start) {
    chapter_ = list.chapter;
    before_ = list.previous;
    after_ = list.next;
    slots_ = std::move(ready);
    const int count = pageCount();
    int page = start.page;
    if (start.kind == Start::Kind::Resume) {
        page = chapter_.read ? 0 : chapter_.lastPage;
    } else if (start.kind == Start::Kind::Last) {
        page = count - 1;
    }
    position_ = count == 0 ? 0 : std::clamp(page, 0, count - 1);  // no pages: the "next chapter" screen
    if (start.kind == Start::Kind::Last && pairing() && count >= 3) {
        position_ = count - 2;
    }
    half_ = start.kind == Start::Kind::Last ? 1 : 0;  // back from the next chapter: a spread's last half

    state_ = State::Ready;
    arrive();
    changed();
}

bool ReaderModel::step(int delta) {
    if (state_ != State::Ready || delta == 0) {
        return false;
    }
    // A split spread (WP-13c): its first half steps forward to its second, its second back to its first. The same page, so
    // no new progress and the same window.
    if (split() && ((delta == 1 && half_ == 0) || (delta == -1 && half_ == 1))) {
        half_ += delta;
        dropZoom();  // a zoomed decode belongs to the half it was made for; the reader asks again for this one
        changed();
        return true;
    }
    int target = position_ + delta;
    if (delta == 1 && partner() >= 0) {
        target = position_ + 2;
    } else if (delta == -1 && pairing() && position_ >= 3 && !isSpread(position_ - 1) && !isSpread(position_ - 2)) {
        target = position_ - 2;
    }
    if (target == pageCount() && straightOn(1)) {
        ++target;
    } else if (target == -1 && straightOn(-1)) {
        --target;
    }
    if (target > pageCount()) {
        const Chapter* next = nextChapter();
        if (next == nullptr) {
            return false;
        }
        load(next->id, Start{Start::Kind::Resume, 0});
        changed();
        return true;
    }
    if (target < -1) {
        const Chapter* previous = previousChapter();
        if (previous == nullptr) {
            return false;
        }
        load(previous->id, Start{Start::Kind::Last, 0});
        changed();
        return true;
    }
    position_ = target;
    half_ = delta > 0 ? 0 : 1;  // a step back lands on a spread's last half (also one not decoded yet)
    arrive();
    changed();
    return true;
}

bool ReaderModel::turn(core::Side side) {
    return step(core::pageStep(side, direction_));
}

void ReaderModel::goTo(int page) {
    if (state_ != State::Ready || pageCount() == 0) {
        return;
    }
    position_ = std::clamp(page, 0, pageCount() - 1);
    half_ = 0;
    arrive();
    changed();
}

bool ReaderModel::openBeside(int by) {
    const Chapter* beside = by > 0 ? nextChapter() : previousChapter();
    if (state_ != State::Ready || beside == nullptr) {
        return false;
    }
    load(beside->id, Start{Start::Kind::Resume, 0});
    changed();
    return true;
}

void ReaderModel::setBetween(bool always) {
    options_.between = always;
    if (state_ == State::Ready) {
        updateWindow();
    }
}

bool ReaderModel::straightOn(int by) const {
    const Chapter* beside = by > 0 ? nextChapter() : previousChapter();
    const Chapter& later = by > 0 && beside != nullptr ? *beside : chapter_;
    return !options_.between && beside != nullptr && !beside->missing && later.skipped == 0 &&
           (by > 0 ? nextChapterReady() : previousList_.has_value());
}

void ReaderModel::setTwoPages(bool on) {
    if (on == options_.twoPages) {
        return;
    }
    options_.twoPages = on;
    dropZoom();
    if (state_ == State::Ready) {
        updateWindow();
        noteProgress();
    }
    changed();
}

bool ReaderModel::pairing() const {
    return options_.twoPages && orientation_ == core::ReaderOrientation::Landscape && fit_ == core::PageFit::Screen;
}

int ReaderModel::partner() const {
    const int next = position_ + 1;
    if (!pairing() || state_ != State::Ready || position_ < 1 || next >= pageCount() || isSpread(position_) || isSpread(next)) {
        return -1;
    }
    // One that failed must not keep the other from being read. It says so when it is turned to.
    return page(next).state == ReaderPage::State::Failed ? -1 : next;
}

bool ReaderModel::ready() const {
    if (state_ != State::Ready || !onPage() || current().state != ReaderPage::State::Ready) {
        return false;
    }
    const int beside = partner();
    return beside < 0 || page(beside).state == ReaderPage::State::Ready;
}

void ReaderModel::noteProgress() {
    if (!onPage()) {
        return;
    }
    const int beside = partner();
    const int last = beside >= 0 && ready() ? beside : position_;
    progress_.shown(chapter_.id, position_, last == pageCount() - 1);
}

void ReaderModel::arrive() {
    dropZoom();  // a zoomed decode belongs to the page it was made for; the reader asks again for the new one
    noteProgress();
    // A page that failed for want of the server loads again when it is turned to (updateWindow starts it).
    if (onPage() && failedForNetwork(slots_[static_cast<std::size_t>(position_)].page)) {
        resetSlot(slots_[static_cast<std::size_t>(position_)]);
    }
    updateWindow();
}

void ReaderModel::resetSlot(Slot& slot) {
    slot.cancel.cancel();
    slot.page = ReaderPage{};
}

void ReaderModel::updateWindow() {
    const int count = pageCount();
    if (count == 0) {
        return;
    }
    const int centre = std::clamp(position_, 0, count - 1);
    const std::vector<int> wanted = core::prefetchOrder(
        centre, count, options_.prefetchBehind + (pairing() ? 1 : 0), options_.prefetchAhead + (pairing() ? 1 : 0));
    const std::set<int> window(wanted.begin(), wanted.end());
    for (int i = 0; i < count; ++i) {
        Slot& slot = slots_[static_cast<std::size_t>(i)];
        if (window.count(i) == 0 && slot.page.state != ReaderPage::State::Waiting) {
            resetSlot(slot);  // let it go: the memory cache keeps it as long as its budget allows
        }
    }
    for (const int i : wanted) {
        Slot& slot = slots_[static_cast<std::size_t>(i)];
        const net::Priority priority = i == position_ || i == partner() ? net::Priority::Reader : net::Priority::Prefetch;
        if (slot.page.state == ReaderPage::State::Waiting) {
            startLoad(slot, chapter_.id, i, priority);
        } else {
            sharpenSpread(slot, chapter_.id, i, priority);  // e.g. a spread prefetched with the next chapter
        }
    }
    backend_.ahead(chapter_.id, centre + 1, options_.pagesAheadOnCard);
    if (options_.backgroundPrefetch && options_.nextChapterPages > 0 &&
        core::nearChapterEnd(centre, count, options_.prefetchAhead) && !next_ && nextChapter() != nullptr) {
        requestNext();
    }
    if (!options_.between && position_ <= 1 && previousAsked_ == 0 && previousChapter() != nullptr) {
        requestPrevious();
    }
}

void ReaderModel::startLoad(Slot& slot, std::int64_t chapterId, int index, net::Priority priority) {
    const core::ImageSize box = boxFor(slot);
    if (image::ImagePtr hit = images_.cached(slot.url, box, image::ImageKind::Page)) {
        slot.page.state = ReaderPage::State::Ready;
        slot.page.image = std::move(hit);
        slot.page.reloading = false;
        const bool known = slot.spread;
        learnShape(slot);
        if (!known && slot.spread) {
            // A spread's plain-box image from the memory cache (a reader opened again, WP-21): found only now, as in
            // onLoaded, so one that splits loads again at its doubled box (most likely from the memory cache too).
            sharpenSpread(slot, chapterId, index, priority);
        }
        return;
    }
    slot.cancel = net::CancelToken();
    if (slot.page.state == ReaderPage::State::Ready) {
        slot.page.reloading = true;  // a spread decoding again for its halves: its smaller image shows meanwhile
    } else {
        slot.page.state = ReaderPage::State::Loading;
    }
    const net::CancelToken token = slot.cancel;
    images_.load(image::LoadRequest{slot.url, box, priority, image::ImageKind::Page, slot.fresh},
                 token,
                 [this, token, chapterId, index](const image::ImageResult& result) {
                     if (token.cancelled()) {
                         return;  // left the window, or the model is gone
                     }
                     onLoaded(chapterId, index, result);
                 });
}

void ReaderModel::onLoaded(std::int64_t chapterId, int index, const image::ImageResult& result) {
    std::vector<Slot>* slots = nullptr;
    if (chapterId == chapter_.id) {
        slots = &slots_;
    } else if (next_ && next_->chapterId == chapterId) {
        slots = &next_->slots;
    }
    if (slots == nullptr || index < 0 || index >= static_cast<int>(slots->size())) {
        return;
    }
    Slot& slot = (*slots)[static_cast<std::size_t>(index)];
    ReaderPage& page = slot.page;
    const bool onScreen = slots == &slots_ && index == position_;
    if (result.ok()) {
        page.state = ReaderPage::State::Ready;
        page.image = result.value();
        page.error = image::ImageError{};
        page.reloading = false;
        slot.fresh = false;
        learnShape(slot);
        if (slot.spread) {
            // Found only now: one that splits decodes again at its doubled box at once (usually before it is on screen).
            sharpenSpread(slot, chapterId, index, onScreen ? net::Priority::Reader : net::Priority::Prefetch);
        }
        if (slots == &slots_) {
            reloadNetworkFailures();
            if (index == position_ || index == position_ + 1) {
                noteProgress();  // the page beside may be the last one
            }
        }
    } else if (page.reloading) {
        page.reloading = false;  // the doubled decode didn't come (busy, memory): the smaller image stays, scaled by the GPU
    } else {
        const image::ImageErrorKind kind = result.error().kind;
        if (kind == image::ImageErrorKind::Paused || (kind == image::ImageErrorKind::Busy && !onScreen)) {
            page.state = ReaderPage::State::Waiting;  // asked for again when it is the page on screen
        } else {
            page.state = ReaderPage::State::Failed;
            page.error = result.error();
        }
    }
    changed();
}

// A page arrived, so the server may answer again: the pages in the window that failed for want of it load again, instead of
// each waiting for its own Retry. Only a success calls this, so a server that is still away can't make it loop.
void ReaderModel::reloadNetworkFailures() {
    bool any = false;
    for (Slot& slot : slots_) {
        if (failedForNetwork(slot.page)) {
            resetSlot(slot);
            any = true;
        }
    }
    if (any) {
        updateWindow();
    }
}

void ReaderModel::requestNext() {
    const Chapter* next = nextChapter();
    if (next == nullptr) {
        return;
    }
    const std::int64_t chapterId = next->id;
    next_ = Prefetched{};
    next_->chapterId = chapterId;
    nextCancel_ = net::CancelToken();
    const net::CancelToken token = nextCancel_;
    backend_.pages(chapterId, token, [this, token, chapterId](const ChapterPages& list, const ReaderError& error) {
        if (!token.cancelled()) {
            onNextPages(chapterId, list, error);
        }
    });
}

void ReaderModel::requestPrevious() {
    previousAsked_ = previousChapter()->id;
    previousList_.reset();
    previousCancel_ = net::CancelToken();
    backend_.pages(previousAsked_, previousCancel_, [this, token = previousCancel_](const ChapterPages& list, const ReaderError& error) {
        if (!token.cancelled() && error.code.empty()) {
            previousList_ = list;
        }
    });
}

void ReaderModel::onNextPages(std::int64_t chapterId, const ChapterPages& list, const ReaderError& error) {
    if (!next_ || next_->chapterId != chapterId || !error.code.empty()) {
        return;  // the next chapter loads its list again when it opens
    }
    next_->list = list;
    next_->slots = makeSlots(next_->list);
    next_->listReady = true;
    const int count = std::min(options_.nextChapterPages, static_cast<int>(next_->slots.size()));
    for (int i = 0; i < count; ++i) {
        startLoad(next_->slots[static_cast<std::size_t>(i)], chapterId, i, net::Priority::Prefetch);
    }
    changed();
}

void ReaderModel::setDirection(core::ReadingDirection direction) {
    if (direction_ == direction) {
        return;
    }
    direction_ = direction;
    changed();
}

void ReaderModel::setFit(core::PageFit fit) {
    if (fit_ == fit) {
        return;
    }
    fit_ = fit;
    decodeAgain();
}

void ReaderModel::setScreen(core::ImageSize screen, core::ReaderOrientation orientation) {
    const core::ImageSize before = pageBox();
    const bool splitBefore = splitting();
    options_.screen = screen;
    orientation_ = orientation;
    const bool splitNow = splitting();
    if (splitNow != splitBefore) {
        half_ = 0;  // a spread that splits now starts at its first half (WP-13c)
    }
    if (pageBox() != before) {
        decodeAgain();  // every page, the known spreads at their new box
    } else if (splitNow != splitBefore) {
        setSpreadBoxes();
    }
}

void ReaderModel::setSpreadSplit(core::SpreadSplit mode) {
    if (mode == options_.spreadSplit) {
        return;
    }
    options_.spreadSplit = mode;
    half_ = 0;
    setSpreadBoxes();
}

void ReaderModel::setSpreadBoxes() {
    // Whether spreads split changed, so the known ones want another box; every other page keeps its image. Split now: they
    // decode again at the doubled box, showing their image meanwhile (updateWindow -> sharpenSpread). Whole again: they load
    // at the plain box (most likely from the memory cache), so they don't keep the bigger image.
    dropZoom();
    if (!splitting()) {
        for (Slot& slot : slots_) {
            if (slot.spread) {
                resetSlot(slot);
            }
        }
    }
    if (state_ == State::Ready) {
        updateWindow();
    }
    changed();
}

void ReaderModel::sharpenSpread(Slot& slot, std::int64_t chapterId, int index, net::Priority priority) {
    // A spread that splits wants its doubled box (boxFor). One decoded smaller (found as a spread only once decoded, or
    // prefetched before the split was on) loads again at it; its smaller image shows meanwhile. Never smaller again.
    const ReaderPage& page = slot.page;
    if (!slot.spread || page.state != ReaderPage::State::Ready || page.reloading || !page.image) {
        return;
    }
    if (core::isSharp(page.image->size(), page.image->sourceSize(), boxFor(slot))) {
        return;
    }
    startLoad(slot, chapterId, index, priority);
}

void ReaderModel::decodeAgain() {
    // Every page decodes again for the new box.
    dropZoom();
    for (Slot& slot : slots_) {
        resetSlot(slot);
    }
    if (next_) {
        nextCancel_.cancel();
        for (Slot& slot : next_->slots) {
            slot.cancel.cancel();
        }
        next_.reset();
    }
    if (state_ == State::Ready) {
        updateWindow();
    }
    changed();
}

void ReaderModel::dropZoom() {
    zoom_.cancel.cancel();
    zoom_ = ZoomLoad{};
}

bool ReaderModel::zoomIsForScreen() const {
    return zoom_.chapterId == chapter_.id && zoom_.index == position_ && zoom_.half == half();
}

void ReaderModel::setPageZoom(float zoom) {
    if (state_ != State::Ready || !onPage()) {
        return;
    }
    const Slot& slot = slots_[static_cast<std::size_t>(position_)];
    const core::ImageSize box = boxForZoom(zoom);
    const bool samePage = zoomIsForScreen();
    // A bigger box that gives no more pixels than the page's own (the source has no more detail, or the cap holds it, like
    // Beta's split spread at maxDecodeScale 2) would decode the same image again: the page's image is as sharp as it gets.
    const image::ImagePtr& own = slot.page.image;
    const bool noSharper =
        own && core::fitInside(own->sourceSize(), box) == core::fitInside(own->sourceSize(), boxFor(slot));
    if (!core::isZoomed(zoom) || box == boxFor(slot) || noSharper) {
        // At the fit (or no bigger box allowed): the page's own image. Let a sharper one go.
        const bool had = zoom_.image != nullptr || zoom_.loading;
        dropZoom();
        zoom_.chapterId = chapter_.id;
        zoom_.index = position_;
        zoom_.half = half();
        zoom_.zoom = zoom;
        if (had) {
            changed();
        }
        return;
    }
    // The same bucket, or a box with no more pixels than the zoomed decode there (or on its way): that one is right.
    const bool sameDetail =
        own && core::fitInside(own->sourceSize(), box) == core::fitInside(own->sourceSize(), zoom_.box);
    if (samePage && zoom_.box.width + zoom_.box.height > 0 && (zoom_.box == box || sameDetail)) {
        zoom_.zoom = zoom;
        return;
    }
    dropZoom();
    zoom_.chapterId = chapter_.id;
    zoom_.index = position_;
    zoom_.half = half();
    zoom_.zoom = zoom;
    zoom_.box = box;
    loadZoomed(position_);
    if (partner() >= 0) {
        loadZoomed(partner());
    }
    changed();
}

void ReaderModel::loadZoomed(int index) {
    const Slot& slot = slots_[static_cast<std::size_t>(index)];
    const core::ImageSize box = zoom_.box;
    if (image::ImagePtr hit = images_.cached(slot.url, box, image::ImageKind::Page)) {
        (index == zoom_.index ? zoom_.image : zoom_.partner) = std::move(hit);
        return;
    }
    zoom_.loading = true;
    // Turned away, zoomed again, or the model is gone: then the token is cancelled (dropZoom).
    images_.load(image::LoadRequest{slot.url, box, net::Priority::Reader, image::ImageKind::Page}, zoom_.cancel,
                 [this, token = zoom_.cancel, index](const image::ImageResult& result) {
                     if (token.cancelled()) {
                         return;
                     }
                     if (index == zoom_.index) {
                         zoom_.loading = false;
                     }
                     // A failed zoomed decode (busy, memory) isn't an error: the fit's image stays, scaled by the GPU.
                     if (result.ok()) {
                         (index == zoom_.index ? zoom_.image : zoom_.partner) = result.value();
                     }
                     changed();
                 });
}

image::ImagePtr ReaderModel::shownImage() const {
    if (!onPage() || current().state != ReaderPage::State::Ready) {
        return nullptr;
    }
    if (zoom_.image && zoomIsForScreen()) {
        return zoom_.image;
    }
    return current().image;
}

image::ImagePtr ReaderModel::shownPartner() const {
    const int beside = partner();
    if (beside < 0) {
        return nullptr;
    }
    return zoom_.partner && zoomIsForScreen() ? zoom_.partner : page(beside).image;
}

core::ImageSize ReaderModel::wantedBox() const {
    return boxForZoom(zoomIsForScreen() ? zoom_.zoom : 1.0f);
}

core::ImageSize ReaderModel::boxForZoom(float zoom) const {
    // A split spread: the doubled box times the zoom (WP-13c), capped like any page.
    return boxAt(onPage() ? slots_[static_cast<std::size_t>(position_)].source : core::ImageSize{}, zoom, split());
}

void ReaderModel::onFrame() {
    progress_.onFrame();
}

void ReaderModel::saveNow() {
    progress_.saveNow();
}

}  // namespace snx::ui
