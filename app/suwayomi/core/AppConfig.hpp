#pragma once

#include <optional>

// The reader's settings, cut down from suwayomi-nx's AppConfig.hpp: we store them elsewhere.
namespace snx::core {

enum class ReadingDirection { LeftToRight, RightToLeft, Vertical };
enum class PageFit { Screen, Width, Height, Original };
enum class ReaderBackground { Black, Gray, White };

// How the console is held while reading. PortraitLeft: a quarter turn to the left (the left Joy-Con at the bottom).
// PortraitRight: a quarter turn to the right.
enum class ReaderOrientation { Landscape, PortraitLeft, PortraitRight };

// What a page turn does to a zoomed page. Reset: the next page shows whole. Keep: it opens at the same zoom, at the corner where
// reading starts.
enum class ZoomOnTurn { Reset, Keep };

// What happens to a double page: one thing for each. Shown as two halves, one after the other (Portrait: only with the console held
// upright), left whole (Never), or ours: whole and turned, held upright, or drawn so big that it fills the screen (Enlarge).
enum class SpreadSplit { Portrait, Always, Never, TurnLeft, TurnRight, Enlarge };

// Ours: where a page that is wider than the screen starts.
enum class PageStart { Direction, Left, Right, Middle };

// How wide the strip is in landscape. In portrait it always fills the width.
enum class StripWidth { Half, ThreeQuarters, Full };

struct ReaderSettings {
    ReadingDirection direction = ReadingDirection::RightToLeft;
    PageFit fit = PageFit::Screen;
    ReaderBackground background = ReaderBackground::Black;
    bool showPageNumber = true;
    ReaderOrientation orientation = ReaderOrientation::Landscape;
    ReaderOrientation lastPortrait = ReaderOrientation::PortraitLeft;
    ZoomOnTurn zoomOnTurn = ZoomOnTurn::Reset;
    SpreadSplit splitSpreads = SpreadSplit::Portrait;
    PageStart start = PageStart::Direction;
    StripWidth stripWidth = StripWidth::Half;
    std::optional<ReaderOrientation> stripOrientation;
    bool twoPages = false;  // side by side, when the screen is wide
    bool between = true;  // the page between two chapters also when nothing asks for it
    bool crop = false;  // cut off empty borders of pages
    bool stripCrop = false;  // and of a long strip's
    bool gaps = false;  // the long strip that `direction` says has gaps between its pages
    int dim = 0;        // percent darker than the console
    int tint = 0;       // one of the app's (reader.cpp), 0: none
    int tintStrength = 50;  // percent
    bool gray = false;
    bool inverted = false;
};

// How the strip is held: its own orientation, else the portrait way used last.
inline ReaderOrientation stripOrientationFor(const ReaderSettings& reader) {
    return reader.stripOrientation.value_or(reader.lastPortrait);
}

}  // namespace snx::core
