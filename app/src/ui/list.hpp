// The app's lists: rows under each other, or covers in a grid. Only what is on screen has views, so length doesn't matter.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "ui/CoverGrid.hpp"

struct Item
{
    std::string title;
    std::string subtitle {}; // rows only
    std::string detail {};   // rows: at the right end; covers: a small tag on the picture
    std::string picture {};  // a name from images.hpp
    std::string mark {};     // rows: small pictures before the detail
    bool chosen   = false;   // rows: one of several that were picked
    int badge     = 0;       // covers: a number on the picture
    bool dim      = false;   // finished, or not to be used
    bool heading  = false;   // rows only: a title above others. It can't be chosen
};

class List : public snx::ui::CoverGrid, private snx::ui::GridSource
{
  public:
    enum Shape
    {
        Rows,
        RowsWithIcons,  // square
        RowsWithCovers,
        Covers
    };

    explicit List(Shape shape);
    ~List() override;

    // Shows other items, from the top or from where it was.
    void set(std::vector<Item> items, bool stay = false);
    // More at the end.
    void add(std::vector<Item> items);
    // The same number of items with other words.
    void change(std::vector<Item> items);
    // One item with other words.
    void change(size_t index, Item item);
    void focusOn(size_t index);
    // A screenful up or down.
    void leap(int by);

    size_t size() const { return items.size(); }
    // The item with the focus. Not when the list is empty or another view has it.
    std::optional<size_t> current();

    std::function<void(size_t)> onSelect;
    // The end of the list is near.
    std::function<void()> onEnd;

  private:
    size_t count() const override { return items.size(); }
    snx::ui::GridCell* makeCell() override;
    void bind(snx::ui::GridCell& cell, size_t index) override;
    void unbind(snx::ui::GridCell& cell) override;
    void select(size_t index) override;
    bool focusable(size_t index) const override { return !items[index].heading; }
    void showing(size_t first, size_t last) override;

    Shape shape;
    std::vector<Item> items;
};
