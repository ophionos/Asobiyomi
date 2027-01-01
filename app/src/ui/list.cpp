#include <algorithm>
#include <cmath>
#include <optional>
#include "list.hpp"

#include "../core.hpp"
#include "../images.hpp"
#include "picture.hpp"
#include "ui/TextFit.hpp"

using snx::ui::GridCell;
using snx::ui::GridMetrics;

// A cover, unless the user wants another number of columns.
static constexpr float COVER_WIDTH = 136;
static constexpr float SPACING = 18, PADDING = 20;
static constexpr float TITLE_SIZE = 18, TITLE_LINE = 1.2f, TITLE_GAP = 8, TITLE_HEIGHT = 46;
// Around a cover with its title, inside the mark of the focus.
static constexpr float ROOM = 8;

static float heightOf(float cover)
{
    return cover * 1.5f;
}

static GridMetrics metrics(List::Shape shape, float cover = COVER_WIDTH, int columns = 0)
{
    switch (shape)
    {
        case List::CompactGrid:
        case List::CoversGrid:
            return { cover, heightOf(cover), SPACING, PADDING, columns };
        case List::ComfortableGrid:
            // The covers are where the compact grid has them.
            return { cover + 2 * ROOM, heightOf(cover) + TITLE_GAP + TITLE_HEIGHT + 2 * ROOM, SPACING - 2 * ROOM, PADDING - ROOM, columns };
        case List::RowsWithCovers:
        case List::MangaRows:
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

// A manga in any of the ways. One class for all, so that a cell with the focus can stay when the user changes the view. It makes
// only the parts that it needs: a screenful of new cells must fit into one frame.
class MangaCell : public GridCell
{
  public:
    MangaCell(List::Shape shape, float cover)
    {
        picture = new Picture(cover, heightOf(cover));
        addView(picture);
        arrange(shape, cover);
    }

    void show(const Item& item, List::Shape shape, float cover)
    {
        if (shape != this->shape || cover != width)
            arrange(shape, cover);
        picture->show(item.picture);
        const auto fit = [&](brls::Label* title, float width, int lines) {
            return snx::ui::fitLines(item.title, width, title->getFont(), TITLE_SIZE, TITLE_LINE, lines);
        };
        const bool row = shape == List::MangaRows;
        if (row)
        {
            beside->setText(item.title);
            under->setText(item.subtitle);
            put(under, !item.subtitle.empty());
        }
        else if (shape == List::CompactGrid)
        {
            snx::ui::setFitted(onCover, fit(onCover, width - 2 * SHADE_PADDING, 2).text);
            shade->invalidate(); // a detached view lays itself out
        }
        else if (shape == List::ComfortableGrid)
        {
            // The mark of the focus ends where the title ends.
            auto fitted    = fit(below, width, 1);
            const bool one = !fitted.cut;
            if (!one)
                fitted = fit(below, width, 2);
            snx::ui::setFitted(below, fitted.text);
            const float title = one ? TITLE_HEIGHT - TITLE_SIZE * TITLE_LINE : TITLE_HEIGHT;
            below->setHeight(title);
            // The label gave it up if the cell had one line before, and this has two.
            below->setIsWrapping(true);
            setHeight(heightOf(width) + TITLE_GAP + title + 2 * ROOM);
        }
        const std::string number = item.badge > 0 ? std::to_string(item.badge) : "";
        // Always in the same corner. The title may take the place at the bottom of the cover.
        set(note, false, row ? "" : item.detail, number.empty() ? 6 : 40);
        set(badge, true, row ? "" : number, 6);
        set(rowNote, false, row ? item.detail : "");
        set(rowBadge, true, row ? number : "");
        choose(item.chosen);
    }

    void clear() { picture->show(""); }

  private:
    static constexpr float SHADE_HEIGHT = 92, SHADE_PADDING = 7;
    static constexpr float ROW_WIDTH = 64, ROW_HEIGHT = 96;

    struct Tag
    {
        brls::Box* box    = nullptr;
        brls::Label* text = nullptr;
    };

    void arrange(List::Shape shape, float cover)
    {
        this->shape      = shape;
        width            = cover;
        const bool row   = shape == List::MangaRows;
        const float room = shape == List::ComfortableGrid ? ROOM : 0;
        setAxis(row ? brls::Axis::ROW : brls::Axis::COLUMN);
        setAlignItems(row ? brls::AlignItems::CENTER : brls::AlignItems::STRETCH);
        setPadding(room, row ? 20 : room, room, row ? 16 : room);
        setCornerRadius(row ? 6 : 4);
        setHighlightCornerRadius(room > 0 ? 10 : 6);
        // A whole cover in a row too, as in the history.
        picture->resize(row ? ROW_WIDTH : width, row ? ROW_HEIGHT : heightOf(width));
        if (shape == List::CompactGrid && !shade)
            makeShade();
        if (shape == List::ComfortableGrid && !below)
            makeBelow();
        if (row && !beside)
            makeBeside();
        if (shade)
        {
            shade->setDetachedPosition(0, heightOf(width) - SHADE_HEIGHT);
            shade->setWidth(width);
            onCover->setWidth(width - 2 * SHADE_PADDING);
        }
        if (below)
            below->setWidth(width);
        for (Tag* tag : { &badge, &note })
            if (tag->box)
                tag->box->setMaxWidth(width - 12);
        put(shade, shape == List::CompactGrid);
        put(below, shape == List::ComfortableGrid);
        put(texts, row);
    }

    void makeShade()
    {
        shade = new Shade();
        shade->detach();
        shade->setHeight(SHADE_HEIGHT);
        shade->setPadding(0, SHADE_PADDING, 6, SHADE_PADDING);
        shade->setJustifyContent(brls::JustifyContent::FLEX_END);
        onCover = label(TITLE_SIZE);
        onCover->setLineHeight(TITLE_LINE);
        onCover->setIsWrapping(true);
        onCover->setTextColor(nvgRGB(255, 255, 255));
        shade->addView(onCover);
        picture->addView(shade);
    }

    void makeBelow()
    {
        below = label(TITLE_SIZE);
        below->setMarginTop(TITLE_GAP);
        below->setLineHeight(TITLE_LINE);
        below->setIsWrapping(true);
        below->setVerticalAlign(brls::VerticalAlign::TOP);
        addView(below);
    }

    void makeBeside()
    {
        texts = new brls::Box(brls::Axis::COLUMN);
        texts->setWidth(0);
        texts->setGrow(1);
        texts->setMarginLeft(18);
        beside = label(22);
        beside->setSingleLine(true);
        under = label(18);
        under->setSingleLine(true);
        under->setMarginTop(6);
        under->setTextColor(brls::Application::getTheme()["asobi/faint"]);
        texts->addView(beside);
        texts->addView(under);
        addView(texts);
    }

    // A tick on the cover, in all of the ways.
    void choose(bool on)
    {
        if (!veil)
        {
            if (!on)
                return;
            brls::Theme theme = brls::Application::getTheme();
            NVGcolor color    = theme["brls/accent"];
            color.a           = 0.55f;
            veil              = new brls::Box();
            veil->detach();
            veil->setDetachedPosition(0, 0);
            veil->setJustifyContent(brls::JustifyContent::CENTER);
            veil->setAlignItems(brls::AlignItems::CENTER);
            veil->setBackgroundColor(color);
            veil->setCornerRadius(4);
            auto* tick = label(48);
            tick->setText("\uE86C"); // in a circle
            tick->setTextColor(theme["brls/button/primary_enabled_text"]);
            veil->addView(tick);
            picture->addView(veil);
        }
        put(veil, on);
        const bool row = shape == List::MangaRows;
        veil->setWidth(row ? ROW_WIDTH : width);
        veil->setHeight(row ? ROW_HEIGHT : heightOf(width));
        veil->invalidate(); // a detached view lays itself out
    }

    static void put(brls::View* view, bool on)
    {
        if (view)
            view->setVisibility(on ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
    }

    // `top`: where it is on the cover. Without it, it is at the end of a row.
    void set(Tag& tag, bool accent, const std::string& text, std::optional<float> top = std::nullopt)
    {
        if (!tag.box)
        {
            if (text.empty())
                return;
            brls::Theme theme = brls::Application::getTheme();
            tag               = { new brls::Box(), label(20) };
            tag.box->setBackgroundColor(accent ? theme["brls/accent"] : nvgRGBA(20, 20, 24, 225));
            tag.box->setCornerRadius(5);
            tag.box->setPadding(3, 8, 1, 8); // letters sit high in their line
            tag.text->setTextColor(accent ? theme["brls/button/primary_enabled_text"] : nvgRGB(255, 255, 255));
            tag.text->setSingleLine(true);
            tag.box->addView(tag.text);
            if (top)
            {
                tag.box->detach(); // before it is added
                tag.box->setMaxWidth(width - 12);
            }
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
    float width; // of the cover in a grid
    Picture* picture;
    Shade* shade         = nullptr;
    brls::Box* veil      = nullptr;
    brls::Label* onCover = nullptr;
    brls::Label* below   = nullptr;
    brls::Box* texts     = nullptr;
    brls::Label* beside  = nullptr;
    brls::Label* under   = nullptr;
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
        title->setFontSize(item.heading ? 20 : item.note ? 18 : 22);
        title->setTextColor(theme[item.heading ? "brls/accent" : item.dim || item.note ? "asobi/faint" : "brls/text"]);
        title->setHorizontalAlign(item.note ? brls::HorizontalAlign::CENTER : brls::HorizontalAlign::LEFT);
        subtitle->setText(item.subtitle);
        subtitle->setTextColor(theme["asobi/faint"]);
        subtitle->setVisibility(item.subtitle.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
        const std::string marks = item.chosen ? "\uE86C" + item.mark : item.mark; // a tick in a circle
        mark->setText(marks);
        mark->setVisibility(marks.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
        NVGcolor chosen = theme["brls/accent"];
        chosen.a        = item.chosen ? 0.2f : 0;
        setBackgroundColor(chosen);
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
    , cover(COVER_WIDTH)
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

void List::setColumns(int columns)
{
    if (columns == this->columns)
        return;
    this->columns = columns;
    setMetrics(metrics(shape));
}

GridMetrics List::metricsFor(float width, const GridMetrics& now)
{
    if (!showsManga() || shape == MangaRows)
        return now;
    cover = columns == 0 ? COVER_WIDTH : std::floor((width - 2 * PADDING + SPACING) / columns - SPACING);
    return metrics(shape, cover, columns);
}

void List::leap(int by)
{
    if (items.empty())
        return;
    const auto last = static_cast<ptrdiff_t>(items.size()) - 1;
    reload(takesFocus(std::clamp<ptrdiff_t>(static_cast<ptrdiff_t>(focusIndex()) + by * static_cast<ptrdiff_t>(screenful()), 0, last)));
}

size_t List::takesFocus(size_t index) const
{
    for (size_t i = index; i < items.size(); i++)
        if (focusable(i))
            return i;
    for (size_t i = std::min(index, items.size()); i-- > 0;)
        if (focusable(i))
            return i;
    return index;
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
    if (focus < this->items.size() && focusable(focus))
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
    reload(takesFocus(focus));
}

void List::add(std::vector<Item> items)
{
    this->items.insert(this->items.end(), std::make_move_iterator(items.begin()), std::make_move_iterator(items.end()));
    appended();
}

void List::change(std::vector<Item> items)
{
    const auto same = [](const Item& a, const Item& b) { return a.title == b.title && a.heading == b.heading && a.note == b.note; };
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

void List::change(std::vector<std::pair<size_t, Item>> changed)
{
    for (auto& [index, item] : changed)
        if (index < items.size())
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
        return new MangaCell(shape, cover);
    return new RowCell(shape);
}

void List::bind(GridCell& cell, size_t index)
{
    if (showsManga())
        static_cast<MangaCell&>(cell).show(items[index], shape, cover);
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
    if (onSelect && index < items.size() && focusable(index))
        onSelect(index);
}

void List::showing(size_t, size_t last)
{
    if (onEnd && !items.empty() && last + 12 >= items.size())
        onEnd();
}
