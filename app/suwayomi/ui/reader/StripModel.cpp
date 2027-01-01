#include "ui/reader/StripModel.hpp"

#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <set>
#include <utility>

namespace snx::ui {

namespace {

// The page failed because the server didn't answer (not because it answered with something broken): worth asking again
// once the server may be back. The same rule as the page reader's.
bool failedForNetwork(const ReaderPage& page) {
    return page.state == ReaderPage::State::Failed &&
           (page.error.kind == image::ImageErrorKind::Network || page.error.kind == image::ImageErrorKind::Timeout);
}

}  // namespace

StripOptions stripOptionsFrom(const core::RuntimeProfile& profile, const core::ReaderSettings& reader) {
    StripOptions options;
    options.width = reader.stripWidth;
    options.between = reader.between;
    options.gaps = reader.gaps;
    options.crop = reader.stripCrop;
    options.screensBehind = profile.stripScreensBehind;
    options.screensAhead = profile.stripScreensAhead;
    options.pagesAheadOnCard = profile.pagesAheadOnCard;
    options.maxZoom = profile.maxZoom;
    options.maxDecodeScale = profile.maxDecodeScale;
    options.zoomPages = profile.stripZoomPages;
    return options;
}

StripModel::StripModel(Backend& backend, image::ImageLoader& images, StripOptions options)
    : backend_(backend), images_(images), options_(std::move(options)), progress_(backend, options_.clock) {
    layout_.setViewHeight(options_.units.height);
}

StripModel::~StripModel() {
    listCancel_.cancel();
    above_.cancel.cancel();
    below_.cancel.cancel();
    for (Part& part : parts_) {
        for (Slot& slot : part.slots) {
            slot.cancel.cancel();
            slot.sharpCancel.cancel();
        }
    }
}

void StripModel::setListener(std::function<void()> listener) {
    listener_ = std::move(listener);
}

void StripModel::changed() {
    moved_ = false;
    if (listener_) {
        listener_();
    }
}

// --- Looking things up ---

StripModel::Part* StripModel::partOf(std::int64_t chapterId) {
    for (Part& part : parts_) {
        if (part.chapter.id == chapterId) {
            return &part;
        }
    }
    return nullptr;
}

const StripModel::Part* StripModel::partOf(std::int64_t chapterId) const {
    for (const Part& part : parts_) {
        if (part.chapter.id == chapterId) {
            return &part;
        }
    }
    return nullptr;
}

const StripModel::Slot* StripModel::slotAt(int item) const {
    const core::StripItem& it = layout_.item(item);
    if (item < 0 || item >= layout_.size() || it.kind != core::StripItemKind::Page) {
        return nullptr;
    }
    const Part* part = partOf(it.chapterId);
    if (part == nullptr || it.page < 0 || it.page >= static_cast<int>(part->slots.size())) {
        return nullptr;
    }
    return &part->slots[static_cast<std::size_t>(it.page)];
}

const ReaderPage& StripModel::pageAt(int item) const {
    static const ReaderPage kNone;
    const Slot* slot = slotAt(item);
    return slot != nullptr ? slot->page : kNone;
}

int StripModel::firstItem(std::size_t part) const {
    int item = 1;  // the band above the first chapter
    for (std::size_t k = 0; k < part && k < parts_.size(); ++k) {
        item += static_cast<int>(parts_[k].slots.size()) + 1;  // its pages and the band below them
    }
    return item;
}

int StripModel::bandIndexOf(int item) const {
    int position = 0;
    for (std::size_t k = 0; k <= parts_.size(); ++k) {
        if (position == item) {
            return static_cast<int>(k);
        }
        if (k < parts_.size()) {
            position += 1 + static_cast<int>(parts_[k].slots.size());
        }
    }
    return -1;
}

StripBand StripModel::band(int item) const {
    StripBand band;
    const int k = bandIndexOf(item);
    if (k < 0 || parts_.empty()) {
        return band;
    }
    const int n = static_cast<int>(parts_.size());
    if (k > 0) {
        band.above = parts_[static_cast<std::size_t>(k - 1)].chapter.id;
    } else if (parts_.front().previous) {
        band.above = parts_.front().previous->id;
    }
    if (k < n) {
        band.below = parts_[static_cast<std::size_t>(k)].chapter.id;
    } else if (parts_.back().next) {
        band.below = parts_.back().next->id;
    }
    const Edge* edge = k == 0 ? &above_ : k == n ? &below_ : nullptr;
    const std::int64_t waitsFor = k == 0 ? band.above : band.below;
    if (edge != nullptr && edge->chapterId != 0 && edge->chapterId == waitsFor) {
        if (edge->loading) {
            band.edge = StripBand::Edge::Loading;
        } else if (edge->failed) {
            band.edge = StripBand::Edge::Failed;
            band.error = edge->error;
        }
    }
    return band;
}

const Chapter* StripModel::chapterById(std::int64_t id) const {
    if (const Part* part = partOf(id)) {
        return &part->chapter;
    }
    for (const Part& part : parts_) {
        for (const std::optional<Chapter>* beside : {&part.previous, &part.next}) {
            if (*beside && (*beside)->id == id) {
                return &**beside;
            }
        }
    }
    return nullptr;
}

std::vector<std::int64_t> StripModel::chaptersHeld() const {
    std::vector<std::int64_t> ids;
    for (const Part& part : parts_) {
        ids.push_back(part.chapter.id);
    }
    return ids;
}

int StripModel::pagesHeld() const {
    int count = 0;
    for (const Part& part : parts_) {
        for (const Slot& slot : part.slots) {
            count += slot.page.state == ReaderPage::State::Ready ? 1 : 0;
        }
    }
    return count;
}

image::ImagePtr StripModel::shownImage(int item) const {
    const Slot* slot = slotAt(item);
    if (slot == nullptr || slot->page.state != ReaderPage::State::Ready || !slot->page.image) {
        return nullptr;
    }
    return slot->sharp ? slot->sharp : slot->page.image;
}

int StripModel::sharpHeld() const {
    int count = 0;
    for (const Part& part : parts_) {
        for (const Slot& slot : part.slots) {
            count += slot.sharp ? 1 : 0;
        }
    }
    return count;
}

bool StripModel::sharpLoading() const {
    for (const Part& part : parts_) {
        for (const Slot& slot : part.slots) {
            if (slot.sharpLoading) {
                return true;
            }
        }
    }
    return false;
}

const Chapter& StripModel::chapter() const {
    static const Chapter kNone;
    const Chapter* chapter = chapterById(readingId_);
    return chapter != nullptr ? *chapter : opening_.id == readingId_ ? opening_ : kNone;
}

int StripModel::pageCount() const {
    const Part* part = partOf(readingId_);
    return part != nullptr ? static_cast<int>(part->slots.size()) : 0;
}

double StripModel::stripWidth() const {
    return core::stripWidth(options_.width, options_.orientation, static_cast<float>(options_.units.width));
}

core::ImageSize StripModel::decodeBox() const {
    return core::stripDecodeBox(options_.width, options_.orientation, options_.screen);
}

core::ImageSize StripModel::zoomBox() const {
    return core::stripZoomDecodeBox(options_.width, options_.orientation, options_.screen, zoom_, options_.maxZoom,
                                    options_.maxDecodeScale);
}

core::ImageSize StripModel::sharpBox(int item) const {
    return core::stripCutBox(zoomBox(), cutAt(item));
}

// --- Empty borders ---

core::StripCut StripModel::cutAt(int item) const {
    const Slot* slot = slotAt(item);
    return slot != nullptr ? slot->cut : core::StripCut{};
}

void StripModel::fitCuts(Part& part) {
    core::StripCut common;
    if (options_.crop && !options_.gaps) {
        std::vector<std::optional<core::StripSides>> sides;
        for (const Slot& slot : part.slots) {
            sides.push_back(slot.sides);
        }
        common = core::commonCut(sides);
        part.cut = common;
    } else if (!options_.crop) {
        part.cut = {};
    }
    const int first = layout_.find(part.chapter.id, 0);
    for (std::size_t i = 0; i < part.slots.size(); ++i) {
        Slot& slot = part.slots[i];
        if (slot.source && !slot.seen) {
            slot.cut = options_.crop && options_.gaps ? slot.content : common;
        }
        if (const int item = first + static_cast<int>(i); first >= 0) {
            if (const double height = heightFor(part, slot); layout_.item(item).height != height) {
                layout_.setHeight(item, height);
            }
        }
    }
}

void StripModel::fitAllCuts() {
    for (Part& part : parts_) {
        for (Slot& slot : part.slots) {
            slot.seen = false;
        }
        fitCuts(part);
    }
}

void StripModel::noteSeen() {
    const auto [first, last] = layout_.overlapping(layout_.top(), layout_.bottom());
    for (int item = first; item < last; ++item) {
        const core::StripItem& it = layout_.item(item);
        Part* part = it.kind == core::StripItemKind::Page ? partOf(it.chapterId) : nullptr;
        if (part != nullptr && part->slots[static_cast<std::size_t>(it.page)].source) {
            part->slots[static_cast<std::size_t>(it.page)].seen = true;
        }
    }
}

// --- Heights ---

double StripModel::pictureHeight(int item) const {
    const core::StripItem& it = layout_.item(item);
    if (it.kind == core::StripItemKind::Band) {
        return it.height > core::kStripGap ? it.height : 0;
    }
    const Part* part = partOf(it.chapterId);
    const bool gap = options_.gaps && part != nullptr && it.page + 1 < static_cast<int>(part->slots.size());
    return it.height - (gap ? core::kStripGap : 0);
}

core::StripItem StripModel::bandItem() const {
    core::StripItem band;
    band.kind = core::StripItemKind::Band;
    band.height = core::stripBandHeight(options_.units.height);
    return band;
}

double StripModel::bandHeight(int k) const {
    const double full = core::stripBandHeight(options_.units.height);
    if (options_.between || k <= 0 || k >= static_cast<int>(parts_.size())) {
        return full;
    }
    const double gap = options_.gaps ? core::kStripGap : 0;
    const Part& below = parts_[static_cast<std::size_t>(k)];
    const std::optional<Chapter>& next = parts_[static_cast<std::size_t>(k - 1)].next;
    return below.chapter.skipped > 0 || (next && next->missing) || below.slots.empty() ? full
                                                                                                   : gap;
}

// A band that isn't needed goes once nobody looks at it. The place on the screen stays.
void StripModel::fitBands(bool alsoOnScreen) {
    for (int k = 0; k <= static_cast<int>(parts_.size()); ++k) {
        const int item = firstItem(static_cast<std::size_t>(k)) - 1;
        const double height = bandHeight(k);
        if (layout_.item(item).height == height) {
            continue;
        }
        const auto [first, last] = layout_.overlapping(layout_.top(), layout_.bottom());
        if (alsoOnScreen || item < first || item >= last) {
            layout_.setHeight(item, height);
        }
    }
}

double StripModel::heightFor(const Part& part, const Slot& slot) const {
    const double gap = options_.gaps && &slot != &part.slots.back() ? core::kStripGap : 0;
    if (slot.page.state == ReaderPage::State::Failed) {
        return options_.units.height + gap;  // the failed band: one screen, with the reason and the retry
    }
    if (slot.source) {
        return core::stripPageHeight(*slot.source, slot.cut, stripWidth()) + gap;
    }
    return (part.shape ? core::stripPageHeight(*part.shape, part.cut, stripWidth())
                       : core::estimatedPageHeight(part.shape, stripWidth())) + gap;
}

std::vector<core::StripItem> StripModel::itemsFor(const Part& part) const {
    std::vector<core::StripItem> items;
    for (std::size_t i = 0; i < part.slots.size(); ++i) {
        core::StripItem item;
        item.kind = core::StripItemKind::Page;
        item.chapterId = part.chapter.id;
        item.page = static_cast<int>(i);
        item.height = heightFor(part, part.slots[i]);
        items.push_back(item);
    }
    return items;
}

void StripModel::refreshHeight(Part& part, int index) {
    const int item = layout_.find(part.chapter.id, index);
    if (item < 0) {
        return;
    }
    const double height = heightFor(part, part.slots[static_cast<std::size_t>(index)]);
    if (layout_.item(item).height != height) {
        layout_.setHeight(item, height);
    }
}

void StripModel::relayout() {
    const core::StripItem band = bandItem();
    for (int item = 0; item < layout_.size(); ++item) {
        const core::StripItem& it = layout_.item(item);
        if (it.kind == core::StripItemKind::Band) {
            if (it.height != band.height && it.height > core::kStripGap) {
                layout_.setHeight(item, band.height);
            }
        } else if (Part* part = partOf(it.chapterId)) {
            refreshHeight(*part, it.page);
        }
    }
}

// --- Opening ---

void StripModel::open(std::int64_t chapterId, int page) {
    if (opened_) {
        return;
    }
    opened_ = true;
    load(chapterId, page);
}

void StripModel::goTo(int page) {
    if (const int item = layout_.find(readingId_, page); state_ == State::Ready && item >= 0) {
        const double height = layout_.itemBottom(item) - layout_.itemTop(item);
        const bool isShort = height < layout_.viewHeight() / 2;
        scrollTo(layout_.itemTop(item) - (isShort ? (layout_.viewHeight() - height) / 2 : 0));
    }
}

const Chapter* StripModel::nextChapter() const {
    const Part* part = partOf(readingId_);
    return part != nullptr && part->next ? &*part->next : nullptr;
}

const Chapter* StripModel::previousChapter() const {
    const Part* part = partOf(readingId_);
    return part != nullptr && part->previous ? &*part->previous : nullptr;
}

bool StripModel::openBeside(int by) {
    const Chapter* beside = by > 0 ? nextChapter() : previousChapter();
    if (state_ != State::Ready || beside == nullptr) {
        return false;
    }
    opening_ = Chapter(*beside);
    // The strip begins anew: scrolling there would pass this chapter's last page, and it would count as read.
    progress_.leave();
    for (Part& part : parts_) {
        for (Slot& slot : part.slots) {
            resetSlot(slot);
        }
    }
    parts_.clear();
    layout_.clear();
    for (Edge* edge : {&above_, &below_}) {
        edge->cancel.cancel();
        *edge = Edge{};
    }
    page_ = -1;
    load(opening_.id, kWhereLeft);
    changed();
    return true;
}

void StripModel::retry() {
    if (state_ == State::Failed) {
        load(openChapter_, openPage_);
    }
}

void StripModel::load(std::int64_t chapterId, int page) {
    openChapter_ = chapterId;
    openPage_ = page;
    readingId_ = chapterId;
    state_ = State::Loading;
    error_ = ReaderError{};
    listCancel_ = net::CancelToken();
    const net::CancelToken token = listCancel_;
    backend_.pages(chapterId, token, [this, token, page](const ChapterPages& list, const ReaderError& error) {
        if (token.cancelled()) {
            return;
        }
        if (!error.code.empty()) {
            state_ = State::Failed;
            error_ = error;
            changed();
            return;
        }
        onOpened(page, list);
    });
}

StripModel::Part StripModel::makePart(const ChapterPages& list) const {
    Part part;
    part.chapter = list.chapter;
    part.previous = list.previous;
    part.next = list.next;
    part.slots.resize(static_cast<std::size_t>(std::max(0, list.count)));
    for (std::size_t i = 0; i < part.slots.size(); ++i) {
        part.slots[i].url = backend_.pageName(list.chapter.id, static_cast<int>(i));
    }
    return part;
}

void StripModel::onOpened(int page, const ChapterPages& list) {
    Part part = makePart(list);
    const int count = static_cast<int>(part.slots.size());
    if (page == kWhereLeft) {
        page = list.chapter.read ? 0 : list.chapter.lastPage;
    }
    const int at = count == 0 ? 0 : std::clamp(page, 0, count - 1);

    parts_.clear();
    layout_.clear();
    std::vector<core::StripItem> items{bandItem()};
    for (const core::StripItem& item : itemsFor(part)) {
        items.push_back(item);
    }
    items.push_back(bandItem());
    layout_.insert(0, std::move(items));
    parts_.push_back(std::move(part));
    readingId_ = parts_.front().chapter.id;

    page_ = count == 0 ? -1 : at;
    spot_ = 0;
    if (count > 0) {
        layout_.pin(core::StripPlace{layout_.find(readingId_, at), 0}, 0);  // the page's top at the screen's top
    }
    state_ = State::Ready;
    update();
    changed();
}

// --- Following the screen ---

void StripModel::update() {
    if (state_ != State::Ready) {
        return;
    }
    if (updating_) {
        again_ = true;  // a change made while update() runs (a synchronous answer): one more round
        return;
    }
    updating_ = true;
    int rounds = 0;
    do {
        again_ = false;
        fitBands();
        noteSeen();
        followMiddle();
        updateWindow();
        dropSharpOffScreen();
        const core::StripEnds ends = core::stripWindowEnds(layout_, options_.screensBehind, options_.screensAhead);
        if (ends.top) {
            requestEdge(false);
        }
        if (ends.bottom) {
            requestEdge(true);
        }
    } while (again_ && ++rounds < 8);  // each round can only join or settle something, so this ends quickly
    updating_ = false;
}

bool StripModel::partRead(const Part& part) const {
    if (part.slots.empty()) {
        return false;
    }
    const Slot& last = part.slots.back();
    if (!last.source && last.page.state != ReaderPage::State::Failed) {
        return false;  // its height is a guess: its bottom isn't really known to be on screen
    }
    const int item = layout_.find(part.chapter.id, static_cast<int>(part.slots.size()) - 1);
    return item >= 0 && layout_.itemBottom(item) <= layout_.bottom() + 0.5;
}

bool StripModel::followMiddle() {
    const core::StripPlace place = layout_.middle();
    bool moved = false;
    if (place.item >= 0 && layout_.item(place.item).kind == core::StripItemKind::Page) {
        const core::StripItem& item = layout_.item(place.item);
        if (item.chapterId != readingId_) {
            // The middle line moved into another chapter: the old one's last state is saved at once.
            if (const Part* old = partOf(readingId_); old != nullptr && page_ >= 0) {
                progress_.shown(readingId_, page_, partRead(*old));
            }
            progress_.leave();
            readingId_ = item.chapterId;
            moved = true;
        }
        moved = moved || item.page != page_;
        page_ = item.page;
        spot_ = place.share;
    }
    // A band under the middle line changes nothing, but the chapter's end may have come on screen.
    if (page_ >= 0) {
        if (const Part* part = partOf(readingId_)) {
            progress_.shown(readingId_, page_, partRead(*part));
        }
    }
    moved_ = moved_ || moved;
    return moved;
}

void StripModel::updateWindow() {
    const std::vector<int> wanted = core::stripPrefetchOrder(layout_, options_.screensBehind, options_.screensAhead);
    std::set<std::pair<std::int64_t, int>> window;  // (chapter, page)
    for (const int item : wanted) {
        const core::StripItem& it = layout_.item(item);
        window.insert({it.chapterId, it.page});
    }
    for (Part& part : parts_) {
        for (std::size_t i = 0; i < part.slots.size(); ++i) {
            Slot& slot = part.slots[i];
            const bool keep = window.count({part.chapter.id, static_cast<int>(i)}) > 0;
            // Let go of what left the window (the memory cache keeps it while its budget allows). A failed page keeps its
            // band: it holds nothing, and its height doesn't jump while scrolling past.
            if (!keep && (slot.page.state == ReaderPage::State::Ready || slot.page.state == ReaderPage::State::Loading)) {
                resetSlot(slot);
            }
        }
    }
    const auto [first, last] = layout_.overlapping(layout_.top(), layout_.bottom());
    for (const int item : wanted) {
        const core::StripItem& it = layout_.item(item);
        Part* part = partOf(it.chapterId);
        if (part == nullptr || it.page < 0 || it.page >= static_cast<int>(part->slots.size())) {
            continue;
        }
        if (part->slots[static_cast<std::size_t>(it.page)].page.state == ReaderPage::State::Waiting) {
            const bool onScreen = item >= first && item < last;
            startLoad(*part, it.page, onScreen ? net::Priority::Reader : net::Priority::Prefetch);
        }
    }
    if (page_ >= 0) {
        backend_.ahead(readingId_, page_ + 1, options_.pagesAheadOnCard);
    }
}

void StripModel::resetSlot(Slot& slot) {
    slot.cancel.cancel();
    slot.page = ReaderPage{};  // the source size stays: the height doesn't change
    dropSharp(slot);
}

void StripModel::startLoad(Part& part, int index, net::Priority priority) {
    Slot& slot = part.slots[static_cast<std::size_t>(index)];
    // As wide as the strip will most likely show it.
    const core::ImageSize box = core::stripCutBox(decodeBox(), slot.source ? slot.cut : part.cut);
    if (image::ImagePtr hit = images_.cached(slot.url, box, image::ImageKind::Page)) {
        arrived(part, index, std::move(hit));
        return;
    }
    slot.cancel = net::CancelToken();
    slot.page.state = ReaderPage::State::Loading;
    const net::CancelToken token = slot.cancel;
    const std::int64_t chapterId = part.chapter.id;
    images_.load(image::LoadRequest{slot.url, box, priority, image::ImageKind::Page, slot.fresh},
                 token,
                 [this, token, chapterId, index](const image::ImageResult& result) {
                     if (token.cancelled()) {
                         return;  // left the window, or the model is gone
                     }
                     onLoaded(chapterId, index, result);
                 });
}

void StripModel::arrived(Part& part, int index, image::ImagePtr image) {
    Slot& slot = part.slots[static_cast<std::size_t>(index)];
    const core::ImageSize source = image->sourceSize();
    slot.page.state = ReaderPage::State::Ready;
    slot.page.image = std::move(image);
    slot.page.error = image::ImageError{};
    slot.fresh = false;
    if (!slot.source) {
        // A page that comes again, perhaps in another size, keeps the borders that were found first.
        slot.sides = slot.page.image->sides();
        const core::TileRect inside = slot.page.image->content();
        const double width = slot.page.image->size().width, height = slot.page.image->size().height;
        slot.content = {inside.x / width, inside.y / height, inside.width / width, inside.height / height};
        if (options_.gaps && options_.crop) {
            part.cut = slot.content;
        }
    }
    slot.source = source;
    part.shape = source;  // the pages not known yet take the chapter's last known shape
    fitCuts(part);
    if (updating_) {
        again_ = true;  // a cached page found by updateWindow: the layout changed under it
    }
}

void StripModel::onLoaded(std::int64_t chapterId, int index, const image::ImageResult& result) {
    Part* part = partOf(chapterId);
    if (part == nullptr || index < 0 || index >= static_cast<int>(part->slots.size())) {
        return;
    }
    Slot& slot = part->slots[static_cast<std::size_t>(index)];
    if (result.ok()) {
        arrived(*part, index, result.value());
        reloadNetworkFailures();
    } else {
        const image::ImageErrorKind kind = result.error().kind;
        const int item = layout_.find(chapterId, index);
        const auto [first, last] = layout_.overlapping(layout_.top(), layout_.bottom());
        const bool onScreen = item >= first && item < last;
        if (kind == image::ImageErrorKind::Paused || (kind == image::ImageErrorKind::Busy && !onScreen)) {
            slot.page.state = ReaderPage::State::Waiting;  // asked for again by the next update
        } else {
            slot.page.state = ReaderPage::State::Failed;
            slot.page.error = result.error();
            refreshHeight(*part, index);
        }
    }
    update();
    changed();
}

// A page arrived, so the server may answer again: the pages that failed for want of it load again (and a neighbouring
// chapter's list that failed the same way is asked for again), instead of each waiting for its own retry. Only a success
// calls this, so a server that is still away can't make it loop.
void StripModel::reloadNetworkFailures() {
    for (Part& part : parts_) {
        for (std::size_t i = 0; i < part.slots.size(); ++i) {
            if (failedForNetwork(part.slots[i].page)) {
                resetSlot(part.slots[i]);
                refreshHeight(part, static_cast<int>(i));
            }
        }
    }
    for (Edge* edge : {&above_, &below_}) {
        if (edge->failed && edge->error.network()) {
            *edge = Edge{};
        }
    }
}

bool StripModel::retryItem(int item) {
    if (state_ != State::Ready || item < 0 || item >= layout_.size()) {
        return false;
    }
    const core::StripItem& it = layout_.item(item);
    if (it.kind == core::StripItemKind::Page) {
        Part* part = partOf(it.chapterId);
        if (part == nullptr) {
            return false;
        }
        Slot& slot = part->slots[static_cast<std::size_t>(it.page)];
        if (slot.page.state != ReaderPage::State::Failed) {
            return false;
        }
        resetSlot(slot);
        slot.fresh = true;
        refreshHeight(*part, it.page);
        startLoad(*part, it.page, net::Priority::Reader);
        update();
        changed();
        return true;
    }
    const int k = bandIndexOf(item);
    Edge* edge = k == 0 ? &above_ : k == static_cast<int>(parts_.size()) ? &below_ : nullptr;
    if (edge == nullptr || !edge->failed) {
        return false;
    }
    *edge = Edge{};
    update();
    changed();
    return true;
}

bool StripModel::retryNearest() {
    if (state_ != State::Ready) {
        return false;
    }
    const auto [first, last] = layout_.overlapping(layout_.top(), layout_.bottom());
    const double middle = layout_.top() + layout_.viewHeight() / 2;
    int best = -1;
    double bestDistance = 0;
    for (int item = first; item < last; ++item) {
        if (pageAt(item).state != ReaderPage::State::Failed || slotAt(item) == nullptr) {
            continue;
        }
        const double centre = (layout_.itemTop(item) + layout_.itemBottom(item)) / 2;
        const double distance = std::abs(centre - middle);
        if (best < 0 || distance < bestDistance) {
            best = item;
            bestDistance = distance;
        }
    }
    if (best >= 0) {
        return retryItem(best);
    }
    for (int item = first; item < last; ++item) {
        if (band(item).edge == StripBand::Edge::Failed) {
            return retryItem(item);
        }
    }
    return false;
}

// --- Joining the neighbours ---

void StripModel::requestEdge(bool below) {
    if (parts_.empty()) {
        return;
    }
    const Part& end = below ? parts_.back() : parts_.front();
    if (end.chapter.id != readingId_) {
        return;  // only the chapter being read gets a neighbour joined: at most one above it and one below
    }
    const std::optional<Chapter>& beside = below ? end.next : end.previous;
    if (!beside) {
        return;  // the strip's real start or end
    }
    const std::int64_t chapterId = beside->id;
    Edge& edge = below ? below_ : above_;
    if (edge.chapterId == chapterId && (edge.loading || edge.failed)) {
        return;  // on its way, or failed: waits for a retry
    }
    edge.cancel.cancel();
    edge = Edge{};
    edge.chapterId = chapterId;
    edge.loading = true;
    const net::CancelToken token = edge.cancel;
    backend_.pages(chapterId, token, [this, token, below, chapterId](const ChapterPages& list, const ReaderError& error) {
        if (!token.cancelled()) {
            onEdge(below, chapterId, list, error);
        }
    });
}

void StripModel::onEdge(bool below, std::int64_t chapterId, const ChapterPages& list, const ReaderError& error) {
    Edge& edge = below ? below_ : above_;
    if (edge.chapterId != chapterId || parts_.empty()) {
        return;
    }
    edge.loading = false;
    if (!error.code.empty()) {
        edge.failed = true;
        edge.error = error;
        changed();
        return;
    }
    // Still that end's neighbour? (The strip may have changed while the list was on its way.)
    const Part& end = below ? parts_.back() : parts_.front();
    const std::optional<Chapter>& beside = below ? end.next : end.previous;
    edge = Edge{};
    if (!beside || beside->id != chapterId || partOf(chapterId) != nullptr) {
        return;
    }
    join(below, makePart(list));
}

void StripModel::join(bool below, Part part) {
    std::vector<core::StripItem> items = itemsFor(part);
    if (below) {
        items.push_back(bandItem());  // the strip's new last band; the old one is now between the two chapters
        layout_.insert(layout_.size(), std::move(items));
        parts_.push_back(std::move(part));
    } else {
        items.insert(items.begin(), bandItem());
        layout_.insert(0, std::move(items));  // above the screen: the layout's anchor keeps the view still
        parts_.insert(parts_.begin(), std::move(part));
    }
    if (parts_.size() > 3) {
        cutFarthest();
    }
    update();
    changed();
}

void StripModel::cutFarthest() {
    std::size_t reading = 0;
    for (std::size_t k = 0; k < parts_.size(); ++k) {
        if (parts_[k].chapter.id == readingId_) {
            reading = k;
        }
    }
    const bool top = reading >= parts_.size() - 1 - reading;  // the end farther from the chapter being read
    const std::size_t cut = top ? 0 : parts_.size() - 1;
    for (Slot& slot : parts_[cut].slots) {
        slot.cancel.cancel();
        slot.sharpCancel.cancel();
    }
    if (top) {
        layout_.erase(0, firstItem(1) - 1);  // its band above and its pages; the band below it is the strip's first now
        above_.cancel.cancel();
        above_ = Edge{};
    } else {
        layout_.erase(firstItem(cut), layout_.size());  // its pages and the band below them
        below_.cancel.cancel();
        below_ = Edge{};
    }
    parts_.erase(parts_.begin() + static_cast<std::ptrdiff_t>(cut));
}

// --- Scrolling and the screen ---

double StripModel::scrollBy(double dy) {
    return scrollTo(layout_.top() + dy);
}

double StripModel::scrollTo(double top) {
    const double moved = layout_.scrollTo(top);
    if (moved != 0) {
        update();
        if (moved_) {
            changed();  // the page or the chapter under the middle line changed
        }
    }
    return moved;
}

void StripModel::setScreen(core::ImageSize units, core::ImageSize screen, core::ReaderOrientation orientation) {
    if (units == options_.units && screen == options_.screen && orientation == options_.orientation) {
        return;
    }
    const core::ImageSize before = decodeBox();
    options_.units = units;
    options_.screen = screen;
    options_.orientation = orientation;
    zoom_ = 1;  // rotating (or docking) goes back to the strip's width (WP-13d)
    layout_.setViewHeight(units.height);
    relayout();
    if (decodeBox() != before) {
        decodeAgain();
    }
    update();
    changed();
}

void StripModel::reload() {
    decodeAgain();
    update();
    changed();
}

void StripModel::setBetween(bool always) {
    options_.between = always;
    if (state_ == State::Ready) {
        fitBands(true);
    }
    update();
    changed();
}

void StripModel::setGaps(bool on) {
    if (on == options_.gaps) {
        return;
    }
    options_.gaps = on;
    fitAllCuts();
    if (state_ == State::Ready) {
        fitBands(true);
    }
    update();
    changed();
}

void StripModel::setCrop(bool on) {
    if (on == options_.crop) {
        return;
    }
    options_.crop = on;
    fitAllCuts();
    update();
    changed();
}

void StripModel::setStripWidth(core::StripWidth width) {
    if (width == options_.width) {
        return;
    }
    const core::ImageSize before = decodeBox();
    options_.width = width;
    if (zoom_ != 1) {
        zoom_ = 1;  // a new strip width goes back to it (WP-13d)
        layout_.setViewHeight(options_.units.height);
    }
    relayout();
    if (decodeBox() != before) {
        decodeAgain();
    }
    update();
    changed();
}

// --- Zoom (WP-13d) ---

void StripModel::setView(float zoom, double top) {
    const float z = core::clampZoom(zoom, options_.maxZoom);
    const bool zoomed = std::fabs(z - zoom_) > 0.0001f;
    if (zoomed) {
        zoom_ = z;
        layout_.setViewHeight(options_.units.height / static_cast<double>(zoom_));
    }
    const double moved = layout_.scrollTo(top);
    if (zoomed || moved != 0) {
        update();
        if (moved_) {
            changed();  // the page or the chapter under the middle line changed
        }
    }
}

bool StripModel::dropSharp(Slot& slot) {
    const bool had = slot.sharp != nullptr || slot.sharpLoading;
    slot.sharpCancel.cancel();
    slot.sharpCancel = net::CancelToken();
    slot.sharp.reset();
    slot.sharpBox = {};
    slot.sharpLoading = false;
    return had;
}

void StripModel::dropSharpOffScreen() {
    // A page that left the screen lets its sharper decode go at once (one coming on screen waits for the next settle).
    const auto [first, last] = layout_.overlapping(layout_.top(), layout_.bottom());
    for (Part& part : parts_) {
        for (std::size_t i = 0; i < part.slots.size(); ++i) {
            Slot& slot = part.slots[i];
            if (slot.sharp == nullptr && !slot.sharpLoading) {
                continue;
            }
            const int item = layout_.find(part.chapter.id, static_cast<int>(i));
            if (item < first || item >= last) {
                dropSharp(slot);
            }
        }
    }
}

void StripModel::sharpenOnScreen() {
    if (state_ != State::Ready) {
        return;
    }
    std::set<std::pair<std::int64_t, int>> keep;  // (chapter, page)
    bool any = false;
    if (core::isZoomed(zoom_) || options_.crop) {
        for (const int item : core::stripSharpPages(layout_, options_.zoomPages)) {
            const core::StripItem& it = layout_.item(item);
            Part* part = partOf(it.chapterId);
            if (part == nullptr || it.page < 0 || it.page >= static_cast<int>(part->slots.size())) {
                continue;
            }
            Slot& slot = part->slots[static_cast<std::size_t>(it.page)];
            const image::ImagePtr& own = slot.page.image;
            if (slot.page.state != ReaderPage::State::Ready || !own) {
                continue;  // still loading: it is sharpened by a later call (the activity calls this while settled)
            }
            const core::ImageSize source = own->sourceSize();
            const core::ImageSize box = sharpBox(item);
            if (core::isSharp(own->size(), source, box)) {
                continue;  // its own decode has all the detail the zoom wants (the source has no more): nothing again
            }
            keep.insert({it.chapterId, it.page});
            if (slot.sharp && core::isSharp(slot.sharp->size(), source, box)) {
                if (slot.sharpLoading) {
                    // A decode for another box is on its way, but the one drawn already has the detail: that one stays.
                    slot.sharpCancel.cancel();
                    slot.sharpCancel = net::CancelToken();
                    slot.sharpLoading = false;
                    slot.sharpBox = {};
                }
                continue;
            }
            if (slot.sharpLoading && slot.sharpBox == box) {
                continue;  // on its way
            }
            requestSharp(*part, it.page, box);
            any = true;
        }
    }
    for (Part& part : parts_) {
        for (std::size_t i = 0; i < part.slots.size(); ++i) {
            if (keep.count({part.chapter.id, static_cast<int>(i)}) == 0 && dropSharp(part.slots[i])) {
                any = true;
            }
        }
    }
    if (any) {
        changed();
    }
}

void StripModel::requestSharp(Part& part, int index, core::ImageSize box) {
    Slot& slot = part.slots[static_cast<std::size_t>(index)];
    // A sharper decode already drawn stays until this one is there.
    slot.sharpCancel.cancel();
    slot.sharpCancel = net::CancelToken();
    slot.sharpBox = box;
    if (image::ImagePtr hit = images_.cached(slot.url, box, image::ImageKind::Page)) {
        slot.sharp = std::move(hit);
        slot.sharpLoading = false;
        return;
    }
    slot.sharpLoading = true;
    const net::CancelToken token = slot.sharpCancel;
    const std::int64_t chapterId = part.chapter.id;
    images_.load(image::LoadRequest{slot.url, box, net::Priority::Reader, image::ImageKind::Page},
                 token,
                 [this, token, chapterId, index, box](const image::ImageResult& result) {
                     if (token.cancelled()) {
                         return;  // left the screen, zoomed again, or the model is gone
                     }
                     Part* part = partOf(chapterId);
                     if (part == nullptr || index < 0 || index >= static_cast<int>(part->slots.size())) {
                         return;
                     }
                     Slot& slot = part->slots[static_cast<std::size_t>(index)];
                     if (!slot.sharpLoading || slot.sharpBox != box) {
                         return;
                     }
                     slot.sharpLoading = false;
                     if (result.ok() && slot.page.state == ReaderPage::State::Ready) {
                         slot.sharp = result.value();
                     }
                     // A failed sharper decode (busy, memory) isn't an error: the page's own decode stays, scaled by the GPU.
                     changed();
                 });
}

void StripModel::decodeAgain() {
    for (Part& part : parts_) {
        for (Slot& slot : part.slots) {
            if (slot.page.state == ReaderPage::State::Ready || slot.page.state == ReaderPage::State::Loading) {
                resetSlot(slot);  // updateWindow loads it again at the new box
            }
        }
    }
}

// --- Progress ---

void StripModel::onFrame() {
    progress_.onFrame();
}

void StripModel::saveNow() {
    progress_.saveNow();
}

}  // namespace snx::ui
