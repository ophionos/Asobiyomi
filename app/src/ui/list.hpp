// The app's lists: rows under each other, or manga as covers or rows. Only what is on screen has views, so length doesn't matter.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "ui/CoverGrid.hpp"

struct Item
{
    std::string title;
    std::string subtitle {}; // rows only, also those of manga
    std::string detail {};   // rows: at the right end; manga: a tag
    std::string picture {};  // a name from images.hpp
    std::string mark {};     // rows: small pictures before the detail
    bool chosen   = false;   // one of several that were picked
    int badge     = 0;       // manga: a number in a tag
    bool dim      = false;   // finished, or not to be used
    bool heading  = false;   // rows only: a title above others. It can't be chosen
    bool note     = false;   // rows only: a remark between others. It can't be chosen either
};

class List : public snx::ui::CoverGrid, private snx::ui::GridSource
{
  public:
    enum Shape
    {
        Rows,
        RowsWithIcons,  // square
        RowsWithCovers,
        // Manga, in one of the ways that the user can choose (views.hpp).
        CompactGrid,     // the title on the cover
        CoversGrid,   // no titles
        ComfortableGrid, // the title below it
        MangaRows
    };

    explicit List(Shape shape);
    ~List() override;

    // From one of the ways to show manga to another. The focus stays on its item.
    void reshape(Shape shape);
    // Of a grid of manga: so many side by side, as large as they fit. 0: covers of the usual size, as many as fit.
    void setColumns(int columns);

    // Shows other items, from the top or from where it was.
    void set(std::vector<Item> items, bool stay = false);
    // More at the end.
    void add(std::vector<Item> items);
    // The same number of items with other words.
    void change(std::vector<Item> items);
    // One item with other words.
    void change(size_t index, Item item);
    // Several at once: one by one, each would fill the screen again.
    void change(std::vector<std::pair<size_t, Item>> items);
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
    // The next item that takes the focus, or else the last one before it.
    size_t takesFocus(size_t index) const;
    bool showsManga() const { return shape >= CompactGrid; }
    size_t count() const override { return items.size(); }
    snx::ui::GridCell* makeCell() override;
    void bind(snx::ui::GridCell& cell, size_t index) override;
    void unbind(snx::ui::GridCell& cell) override;
    void select(size_t index) override;
    bool focusable(size_t index) const override { return !items[index].heading && !items[index].note; }
    void showing(size_t first, size_t last) override;
    snx::ui::GridMetrics metricsFor(float width, const snx::ui::GridMetrics& now) override;

    Shape shape;
    int columns = 0;
    float cover; // how wide one is
    std::vector<Item> items;
};
