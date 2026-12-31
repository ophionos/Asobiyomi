#include <algorithm>
#include <optional>
#include "list.hpp"

#include "../core.hpp"
#include "../images.hpp"
#include "picture.hpp"
#include "ui/TextFit.hpp"

using snx::ui::GridCell;
using snx::ui::GridMetrics;

static constexpr float COVER_WIDTH = 136, COVER_HEIGHT = 204;
static constexpr float TITLE_SIZE = 18, TITLE_LINE = 1.2f;

static GridMetrics metrics(List::Shape shape)
{
    switch (shape)
    {
        case List::CompactGrid:
            return { COVER_WIDTH, COVER_HEIGHT, 18, 20, 0 };
        case List::ComfortableGrid:
            return { COVER_WIDTH, COVER_HEIGHT + 8 + 46, 18, 20, 0 };
        case List::RowsWithCovers:
            return { 0, 112, 4, 24, 1 };
        default:
            return { 0, 76, 4, 24, 1 };
    }
}

static brls::Label* label(float size)
{
    auto* label = new brls::Label();
    label->setFontSize(size);
    label->setAutoAnimate(false);
    return label;
}

// Makes a cover dark behind its title, so that it can be read on any picture.
class Shade : public brls::Box
{
  public:
    Shade()
        : Box(brls::Axis::COLUMN)
    {
    }

    void draw(NVGcontext* vg, float x, float y, float width, float height, brls::Style style, brls::FrameContext* ctx) override
    {
        constexpr float FADE = 32;
        const float text     = getChildren()[0]->getY();
        const float top      = std::max(y, text - FADE);
        nvgBeginPath(vg);
        nvgRoundedRectVarying(vg, x, top, width, y + height - top, 0, 0, 4, 4);
        nvgFillPaint(vg, nvgLinearGradient(vg, 0, text - FADE, 0, text, a(nvgRGBA(0, 0, 0, 0)), a(nvgRGBA(0, 0, 0, 170))));
        nvgFill(vg);
        Box::draw(vg, x, y, width, height, style, ctx);
    }
};

// A manga in any of the three ways. One class for all, so that a cell with the focus can stay when the user changes the view. It makes
// only the parts that it needs: a screenful of new cells must fit into one frame.
class MangaCell : public GridCell
{
  public:
    explicit MangaCell(List::Shape shape)
    {
        setHighlightCornerRadius(6);
        picture = new Picture(COVER_WIDTH, COVER_HEIGHT);
        addView(picture);
        arrange(shape);
    }

    void show(const Item& item, List::Shape shape)
    {
        if (shape != this->shape)
            arrange(shape);
        picture->show(item.picture);
        const auto fit = [&](brls::Label* title, float width) {
            title->setText(snx::ui::fitLines(item.title, width, title->getFont(), TITLE_SIZE, TITLE_LINE, 2).text);
        };
        const bool row = shape == List::MangaRows;
        if (row)
            beside->setText(item.title);
        else if (shape == List::CompactGrid)
        {
            fit(onCover, COVER_WIDTH - 2 * SHADE_PADDING);
            shade->invalidate(); // a detached view lays itself out
        }
        else
            fit(below, COVER_WIDTH);
        const std::string number = item.badge > 0 ? std::to_string(item.badge) : "";
        // The title takes the place at the bottom of the cover.
        const float noteTop = shape == List::ComfortableGrid ? COVER_HEIGHT - 32 : number.empty() ? 6 : 36;
        set(note, NOTE, row ? "" : item.detail, noteTop);
        set(badge, BADGE, row ? "" : number, 6);
        set(rowNote, NOTE, row ? item.detail : "");
        set(rowBadge, BADGE, row ? number : "");
    }

    void clear() { picture->show(""); }

  private:
    static constexpr float SHADE_HEIGHT = 92, SHADE_PADDING = 7;
    static constexpr NVGcolor BADGE = { { { 0, 120 / 255.0f, 170 / 255.0f, 1 } } };
    static constexpr NVGcolor NOTE  = { { { 20 / 255.0f, 20 / 255.0f, 24 / 255.0f, 225 / 255.0f } } };

    struct Tag
    {
        brls::Box* box    = nullptr;
        brls::Label* text = nullptr;
    };

    void arrange(List::Shape shape)
    {
        this->shape    = shape;
        const bool row = shape == List::MangaRows;
        setAxis(row ? brls::Axis::ROW : brls::Axis::COLUMN);
        setAlignItems(row ? brls::AlignItems::CENTER : brls::AlignItems::STRETCH);
        setPadding(0, row ? 20 : 0, 0, row ? 16 : 0);
        setCornerRadius(row ? 6 : 4);
        // Square in a row, as in Mihon.
        picture->resize(row ? 60 : COVER_WIDTH, row ? 60 : COVER_HEIGHT);
        if (shape == List::CompactGrid && !shade)
            makeShade();
        if (shape == List::ComfortableGrid && !below)
            makeBelow();
        if (row && !beside)
            makeBeside();
        put(shade, shape == List::CompactGrid);
        put(below, shape == List::ComfortableGrid);
        put(beside, row);
    }

    void makeShade()
    {
        shade = new Shade();
        shade->detach();
        shade->setDetachedPosition(0, COVER_HEIGHT - SHADE_HEIGHT);
        shade->setWidth(COVER_WIDTH);
        shade->setHeight(SHADE_HEIGHT);
        shade->setPadding(0, SHADE_PADDING, 6, SHADE_PADDING);
        shade->setJustifyContent(brls::JustifyContent::FLEX_END);
        onCover = label(TITLE_SIZE);
        onCover->setWidth(COVER_WIDTH - 2 * SHADE_PADDING);
        onCover->setLineHeight(TITLE_LINE);
        onCover->setIsWrapping(true);
        onCover->setTextColor(nvgRGB(255, 255, 255));
        shade->addView(onCover);
        picture->addView(shade);
    }

    void makeBelow()
    {
        below = label(TITLE_SIZE);
        below->setWidth(COVER_WIDTH);
        below->setHeight(46);
        below->setMarginTop(8);
        below->setLineHeight(TITLE_LINE);
        below->setIsWrapping(true);
        below->setVerticalAlign(brls::VerticalAlign::TOP);
        addView(below);
    }

    void makeBeside()
    {
        beside = label(22);
        beside->setSingleLine(true);
        beside->setWidth(0);
        beside->setGrow(1);
        beside->setMarginLeft(18);
        addView(beside);
    }

    static void put(brls::View* view, bool on)
    {
        if (view)
            view->setVisibility(on ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
    }

    // `top`: where it is on the cover. Without it, it is at the end of a row.
    void set(Tag& tag, NVGcolor color, const std::string& text, std::optional<float> top = std::nullopt)
    {
        if (!tag.box)
        {
            if (text.empty())
                return;
            tag = { new brls::Box(), label(16) };
            tag.box->setBackgroundColor(color);
            tag.box->setCornerRadius(4);
            tag.box->setPadding(1, 7, 1, 7);
            tag.text->setTextColor(nvgRGB(255, 255, 255));
            tag.box->addView(tag.text);
            if (top)
                tag.box->detach(); // before it is added
            else
                tag.box->setMarginLeft(14);
            (top ? static_cast<brls::Box*>(picture) : this)->addView(tag.box);
        }
        if (top)
            tag.box->setDetachedPosition(6, *top);
        put(tag.box, !text.empty());
        tag.text->setText(text);
        tag.box->invalidate(); // a detached view lays itself out
    }

    List::Shape shape;
    Picture* picture;
    Shade* shade         = nullptr;
    brls::Label* onCover = nullptr;
    brls::Label* below   = nullptr;
    brls::Label* beside  = nullptr;
    Tag badge, note, rowBadge, rowNote;
};

class RowCell : public GridCell
{
  public:
    explicit RowCell(List::Shape shape)
    {
        setAxis(brls::Axis::ROW);
        setAlignItems(brls::AlignItems::CENTER);
        setPadding(0, 20, 0, 16);
        setCornerRadius(6);
        if (shape == List::RowsWithIcons)
            picture = new Picture(52, 52);
        else if (shape == List::RowsWithCovers)
            picture = new Picture(64, 96);
        if (picture)
        {
            picture->setMarginRight(18);
            addView(picture);
        }
        auto* texts = new brls::Box(brls::Axis::COLUMN);
        texts->setWidth(0);
        texts->setGrow(1);
        title = label(22);
        title->setSingleLine(true);
        subtitle = label(18);
        subtitle->setSingleLine(true);
        subtitle->setMarginTop(3);
        texts->addView(title);
        texts->addView(subtitle);
        addView(texts);
        mark = label(22);
        mark->setTextColor(brls::Application::getTheme()["brls/accent"]);
        mark->setMarginLeft(20);
        addView(mark);
        detail = label(18);
        detail->setMarginLeft(14);
        addView(detail);
    }

    void show(const Item& item)
    {
        brls::Theme theme = brls::Application::getTheme();
        if (picture)
        {
            picture->show(item.picture);
            picture->setVisibility(item.heading ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
        }
        title->setText(item.title);
        title->setFontSize(item.heading ? 20 : 22);
        title->setTextColor(theme[item.heading ? "brls/accent" : item.dim ? "asobi/faint" : "brls/text"]);
        subtitle->setText(item.subtitle);
        subtitle->setTextColor(theme["asobi/faint"]);
        subtitle->setVisibility(item.subtitle.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
        const std::string marks = item.chosen ? "\uE86C" + item.mark : item.mark; // a tick in a circle
        mark->setText(marks);
        mark->setVisibility(marks.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
        setBackgroundColor(item.chosen ? nvgRGBA(0, 160, 220, 50) : nvgRGBA(0, 0, 0, 0));
        detail->setText(item.detail);
        detail->setTextColor(theme["asobi/faint"]);
        detail->setVisibility(item.detail.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
        setLineBottom(item.heading ? 1 : 0);
        setLineColor(theme["asobi/line"]);
    }

    void clear()
    {
        if (picture)
            picture->show("");
    }

  private:
    Picture* picture = nullptr;
    brls::Label* title;
    brls::Label* subtitle;
    brls::Label* mark;
    brls::Label* detail;
};

List::List(Shape shape)
    : CoverGrid(metrics(shape))
    , shape(shape)
{
    setGrow(1);
    setSource(this);
    // A screenful at a time.
    for (const auto& [which, by] : { std::pair { brls::BUTTON_LT, -1 }, std::pair { brls::BUTTON_RT, 1 } })
        registerAction("", which, [this, by = by](brls::View*) {
            leap(by);
            return true;
        }, true, true);
}

void List::reshape(Shape shape)
{
    if (shape == this->shape)
        return;
    this->shape = shape;
    setMetrics(metrics(shape));
}

void List::leap(int by)
{
    if (items.empty())
        return;
    const auto last = static_cast<ptrdiff_t>(items.size()) - 1;
    auto to         = std::clamp<ptrdiff_t>(static_cast<ptrdiff_t>(focusIndex()) + by * static_cast<ptrdiff_t>(screenful()), 0, last);
    while (to < last && items[to].heading)
        to++;
    reload(to);
}

List::~List()
{
    // To see in the tests that a long list needs no more of them than a short one.
    if (items.size() > 100)
        core::log(fmt::format("list closed: {} items in {} cells, {} MB of pictures", items.size(), cells(),
            images::textures().used() / 1048576));
    setSource(nullptr);
}

void List::set(std::vector<Item> items, bool stay)
{
    size_t focus = stay ? focusIndex() : 0;
    if (focus < this->items.size() && !this->items[focus].heading)
    {
        // The focus follows its item to another place.
        const Item& before = this->items[focus];
        const auto away    = [focus](size_t i) { return i > focus ? i - focus : focus - i; };
        std::optional<size_t> nearest;
        for (size_t i = 0; i < items.size(); i++)
            if (items[i].picture == before.picture && items[i].title == before.title && (!nearest || away(i) < away(*nearest)))
                nearest = i;
        focus = nearest.value_or(focus);
    }
    this->items = std::move(items);
    while (focus + 1 < this->items.size() && this->items[focus].heading)
        focus++;
    reload(focus);
}

void List::add(std::vector<Item> items)
{
    this->items.insert(this->items.end(), std::make_move_iterator(items.begin()), std::make_move_iterator(items.end()));
    appended();
}

void List::change(std::vector<Item> items)
{
    const auto same = [](const Item& a, const Item& b) { return a.title == b.title && a.heading == b.heading; };
    if (!std::equal(items.begin(), items.end(), this->items.begin(), this->items.end(), same))
        return set(std::move(items), true);
    this->items = std::move(items);
    rebind();
}

void List::change(size_t index, Item item)
{
    if (index >= items.size())
        return;
    items[index] = std::move(item);
    rebind();
}

void List::focusOn(size_t index)
{
    if (index < items.size())
        reload(index);
}

std::optional<size_t> List::current()
{
    auto* cell = dynamic_cast<GridCell*>(brls::Application::getCurrentFocus());
    if (!cell || focusIndex() >= items.size())
        return std::nullopt;
    for (brls::View* view = cell; view; view = view->getParent())
        if (view == this)
            return focusIndex();
    return std::nullopt;
}

GridCell* List::makeCell()
{
    if (showsManga())
        return new MangaCell(shape);
    return new RowCell(shape);
}

void List::bind(GridCell& cell, size_t index)
{
    if (showsManga())
        static_cast<MangaCell&>(cell).show(items[index], shape);
    else
        static_cast<RowCell&>(cell).show(items[index]);
}

void List::unbind(GridCell& cell)
{
    if (showsManga())
        static_cast<MangaCell&>(cell).clear();
    else
        static_cast<RowCell&>(cell).clear();
}

void List::select(size_t index)
{
    if (onSelect && index < items.size() && !items[index].heading)
        onSelect(index);
}

void List::showing(size_t, size_t last)
{
    if (onEnd && !items.empty() && last + 12 >= items.size())
        onEnd();
}
