// The grid of covers: where cells are and how the focus moves. From suwayomi-nx's test_ui_library.cpp.
#include <doctest/doctest.h>

#include "ui/GridLayout.hpp"

using namespace snx::ui;

TEST_CASE("grid: columns, positions, the visible rows and focus moves") {
    // 5 cells of 160 with 20 between fit in 900 - 2*10 = 880 (5*160 + 4*20 = 880).
    const GridLayout grid(900, {160, 260, 20, 10});
    CHECK(grid.columns() == 5);
    CHECK(GridLayout(899, {160, 260, 20, 10}).columns() == 4);
    CHECK(GridLayout(50, {160, 260, 20, 10}).columns() == 1);
    CHECK(grid.rows(0) == 0);
    CHECK(grid.rows(11) == 3);
    CHECK(grid.contentHeight(0) == doctest::Approx(20));
    CHECK(grid.contentHeight(11) == doctest::Approx(10 + 3 * 260 + 2 * 20 + 10));
    CHECK(grid.origin(0).x == doctest::Approx(10));
    CHECK(grid.origin(6).x == doctest::Approx(10 + 180));
    CHECK(grid.origin(6).y == doctest::Approx(10 + 280));
    CHECK(GridLayout(1000, {160, 260, 20, 10}).origin(0).x == doctest::Approx(60));  // centred: 100 left over

    // Rows are 280 apart (260 + 20); the content starts at 10.
    auto range = grid.visible(0, 600, 100);
    CHECK(range.first == 0);
    CHECK(range.last == 15);  // rows 0..2 (row 2 starts at 570)
    range = grid.visible(280, 260, 100);  // exactly row 1
    CHECK(range.first == 5);
    CHECK(range.last == 10);
    range = grid.visible(281, 300, 100, 1);  // row 1, the top 11 px of row 2 (it starts at 570), plus one extra row
    CHECK(range.first == 5);
    CHECK(range.last == 20);
    CHECK(grid.visible(5000, 600, 12).first == 12);
    CHECK(grid.visible(5000, 600, 12).last == 12);
    CHECK(grid.visible(0, 600, 0).last == 0);

    CHECK_FALSE(grid.neighbour(0, GridMove::Up, 12).has_value());
    CHECK_FALSE(grid.neighbour(5, GridMove::Left, 12).has_value());
    CHECK_FALSE(grid.neighbour(4, GridMove::Right, 12).has_value());
    CHECK_FALSE(grid.neighbour(11, GridMove::Right, 12).has_value());
    CHECK(grid.neighbour(1, GridMove::Right, 12) == 2u);
    CHECK(grid.neighbour(7, GridMove::Up, 12) == 2u);
    CHECK(grid.neighbour(2, GridMove::Down, 12) == 7u);
    CHECK(grid.neighbour(8, GridMove::Down, 12) == 11u);  // the last row is short: its last cell
    CHECK_FALSE(grid.neighbour(11, GridMove::Down, 12).has_value());
    CHECK_FALSE(grid.neighbour(12, GridMove::Down, 12).has_value());
}

TEST_CASE("grid (WP-14b): exactly N columns; empty places can't take the focus") {
    // Search all: 6 columns whatever the width; the cells keep their own width, centred.
    const GridMetrics six{192, 230, 16, 24, 6};
    CHECK(GridLayout(1280, six).columns() == 6);
    CHECK(GridLayout(600, six).columns() == 6);
    CHECK(GridLayout(1280, six).origin(0).x == doctest::Approx(24));  // 6 * 192 + 5 * 16 = 1232 = 1280 - 2 * 24
    CHECK(GridLayout(1280, six).origin(7).x == doctest::Approx(24 + 208));
    CHECK(GridLayout(1280, six).origin(7).y == doctest::Approx(24 + 246));

    // Rows of a card + 5 covers: row 0 has 5 covers, row 1 has 2, row 2 none, row 3 has 3.
    const GridLayout grid(1280, six);
    const std::vector<int> covers = {5, 2, 0, 3};
    const GridFocusable focusable = [&](std::size_t i) {
        const std::size_t row = i / 6;
        const std::size_t column = i % 6;
        return column == 0 || static_cast<int>(column) <= covers[row];
    };
    const std::size_t count = 24;
    // Right stops at a row's last cover; Left goes back over covers to the card.
    CHECK(grid.neighbour(6, GridMove::Right, count, focusable) == 7u);
    CHECK(grid.neighbour(7, GridMove::Right, count, focusable) == 8u);
    CHECK_FALSE(grid.neighbour(8, GridMove::Right, count, focusable).has_value());
    CHECK_FALSE(grid.neighbour(12, GridMove::Right, count, focusable).has_value());  // Nothing found: only the card
    CHECK(grid.neighbour(8, GridMove::Left, count, focusable) == 7u);
    CHECK_FALSE(grid.neighbour(6, GridMove::Left, count, focusable).has_value());
    // Down from cover 5 of row 0 into row 1 (2 covers) lands on its last cover; into row 2 on its card.
    CHECK(grid.neighbour(5, GridMove::Down, count, focusable) == 8u);
    CHECK(grid.neighbour(8, GridMove::Down, count, focusable) == 12u);
    CHECK(grid.neighbour(12, GridMove::Down, count, focusable) == 18u);
    CHECK(grid.neighbour(21, GridMove::Up, count, focusable) == 12u);  // row 3's cover 3 → row 2's card
    CHECK(grid.neighbour(12, GridMove::Up, count, focusable) == 6u);
    CHECK(grid.neighbour(8, GridMove::Up, count, focusable) == 2u);
    CHECK_FALSE(grid.neighbour(21, GridMove::Down, count, focusable).has_value());
    // A row nothing in can take the focus is skipped (not our rows, which always have their card).
    const GridFocusable noRow2 = [&](std::size_t i) { return i / 6 != 2 && focusable(i); };
    CHECK(grid.neighbour(8, GridMove::Down, count, noRow2) == 20u);
    CHECK(grid.neighbour(19, GridMove::Up, count, noRow2) == 7u);
    // Without a rule: as before.
    CHECK(grid.neighbour(8, GridMove::Right, count) == 9u);

    // The focus asked for an empty place goes to the nearest one before it in the row.
    CHECK(grid.focusableNear(10, count, focusable) == 8u);
    CHECK(grid.focusableNear(15, count, focusable) == 12u);
    CHECK(grid.focusableNear(7, count, focusable) == 7u);
    CHECK(grid.focusableNear(10, count, {}) == 10u);
}
