#include <algorithm>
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
        case List::Covers:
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

class CoverCell : public GridCell
{
  public:
    CoverCell()
    {
        setAxis(brls::Axis::COLUMN);
        setCornerRadius(4);
        setHighlightCornerRadius(6);
        picture = new Picture(COVER_WIDTH, COVER_HEIGHT);
        addView(picture);
        badge = tag(nvgRGB(0, 120, 170), 6);
        note  = tag(nvgRGBA(20, 20, 24, 225), COVER_HEIGHT - 32);
        title = label(TITLE_SIZE);
        title->setWidth(COVER_WIDTH);
        title->setHeight(46);
        title->setMarginTop(8);
        title->setLineHeight(TITLE_LINE);
        title->setIsWrapping(true);
        title->setVerticalAlign(brls::VerticalAlign::TOP);
        addView(title);
    }

    void show(const Item& item)
    {
        picture->show(item.picture);
        title->setText(snx::ui::fitLines(item.title, COVER_WIDTH, title->getFont(), TITLE_SIZE, TITLE_LINE, 2).text);
        set(badge, item.badge > 0 ? std::to_string(item.badge) : "");
        set(note, item.detail);
    }

    void clear() { picture->show(""); }

  private:
    struct Tag
    {
        brls::Box* box;
        brls::Label* text;
    };

    // On top of the picture.
    Tag tag(NVGcolor color, float top)
    {
        Tag tag { new brls::Box(), label(16) };
        tag.box->detach();
        tag.box->setDetachedPosition(6, top);
        tag.box->setBackgroundColor(color);
        tag.box->setCornerRadius(4);
        tag.box->setPadding(1, 7, 1, 7);
        tag.text->setTextColor(nvgRGB(255, 255, 255));
        tag.box->addView(tag.text);
        picture->addView(tag.box);
        return tag;
    }

    static void set(const Tag& tag, const std::string& text)
    {
        tag.box->setVisibility(text.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
        tag.text->setText(text);
        tag.box->invalidate(); // a detached view lays itself out
    }

    Picture* picture;
    Tag badge, note;
    brls::Label* title;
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
    if (shape == Covers)
        return new CoverCell();
    return new RowCell(shape);
}

void List::bind(GridCell& cell, size_t index)
{
    if (shape == Covers)
        static_cast<CoverCell&>(cell).show(items[index]);
    else
        static_cast<RowCell&>(cell).show(items[index]);
}

void List::unbind(GridCell& cell)
{
    if (shape == Covers)
        static_cast<CoverCell&>(cell).clear();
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
