#pragma once

#include <algorithm>
#include <cstdint>
#include <functional>
#include <optional>
#include <string>

#include "net/CancelToken.hpp"

// What the reader needs from the rest of the app. Ours: suwayomi-nx asks its server here.
namespace snx::ui {

struct Chapter {
    std::int64_t id = 0;
    std::string name;
    bool read = false;
    int lastPage = 0;  // where it was left
    bool missing = false;  // neither on the card nor to be had now
    int skipped = 0;       // so many chapters are missing right before it
    bool bookmark = false;
};

struct ChapterPages {
    Chapter chapter;
    std::optional<Chapter> previous;  // in reading order
    std::optional<Chapter> next;
    int count = 0;
};

// A code for the interface (docs/DECISIONS.md, D16). Empty: no error.
struct ReaderError {
    std::string code;
    std::string detail;
    bool network() const { return code == "offline" || code == "timeout" || code == "connection" || code == "no_such_site"; }
};

struct Progress {
    std::int64_t chapter = 0;
    int page = 0;
    bool finished = false;
    std::int64_t milliseconds = 0;  // spent reading since the last one
};

class Backend {
  public:
    virtual ~Backend() = default;
    // `done` runs once, later, on the main thread, unless it is cancelled.
    virtual void pages(std::int64_t chapter, net::CancelToken cancel,
                       std::function<void(const ChapterPages&, const ReaderError&)> done) = 0;
    // The page's name for the image loader.
    virtual std::string pageName(std::int64_t chapter, int index) = 0;
    // Loads these pages onto the card, in place of those it was asked for before. Asked again and again with the same.
    virtual void ahead(std::int64_t chapter, int from, int count) = 0;
    virtual void save(const Progress& progress) = 0;
};

// Saves where the reader is, but not at every page: some turn fast, and each save writes to the card. Leaving a chapter,
// closing and sleep save at once.
class ProgressKeeper {
  public:
    ProgressKeeper(Backend& backend, std::function<std::int64_t()> clock) : backend_(backend), clock_(std::move(clock)) {}
    ~ProgressKeeper() { saveNow(); }

    void shown(std::int64_t chapter, int page, bool finished) {
        const std::int64_t now = clock_();
        if (now_.chapter != chapter) {
            saveNow();
            now_ = Progress{chapter, page, finished, 0};
            savedFinished_ = false;
            changed_ = true;
            since_ = seen_ = now;
        } else if (now_.page != page || (finished && !now_.finished)) {
            count(now);
            // Finished stays so when one leafs back a little: the chapter was read.
            now_.page = page;
            now_.finished = now_.finished || finished;
            changed_ = true;
        }
        if (changed_ && now_.finished && !savedFinished_) {
            saveNow();
        }
    }
    void onFrame() {
        if (changed_ && clock_() - since_ >= kEveryMs) {
            saveNow();
        }
    }
    void saveNow() {
        if (!changed_) {
            return;
        }
        count(clock_());
        backend_.save(now_);
        savedFinished_ = now_.finished;
        now_.milliseconds = 0;
        changed_ = false;
        since_ = seen_;
    }
    // Nothing is shown any more.
    void leave() {
        saveNow();
        now_ = Progress{};
        savedFinished_ = false;
    }
    bool finished(std::int64_t chapter) const { return now_.chapter == chapter && now_.finished; }

  private:
    static constexpr std::int64_t kEveryMs = 5000;
    static constexpr std::int64_t kLongestLookMs = 5 * 60 * 1000;  // longer on one page is a break, not reading

    void count(std::int64_t now) {
        now_.milliseconds += std::min(now - seen_, kLongestLookMs);
        seen_ = now;
    }

    Backend& backend_;
    std::function<std::int64_t()> clock_;
    Progress now_;
    bool changed_ = false;
    bool savedFinished_ = false;
    std::int64_t since_ = 0;  // when the last save was
    std::int64_t seen_ = 0;   // until when the time is counted
};

}  // namespace snx::ui
