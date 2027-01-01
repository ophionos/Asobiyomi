// Reading a chapter: pages, or one long strip. What it shows and when is in suwayomi/ui/reader, which knows neither borealis nor
// our core; here are the buttons, the messages and the settings. Adapted from suwayomi-nx's ReaderActivity.
#include "reader.hpp"

#include <malloc.h>

#include <array>
#include <chrono>
#include <cmath>
#include <map>
#ifdef __SWITCH__
#include <switch.h>
#endif

#include "../images.hpp"
#include "../script.hpp"
#include "../settings.hpp"
#include "../ui/page_slider.hpp"
#include "../ui/touch_zones.hpp"
#include "cover.hpp"
#include "screen.hpp"
#include "web_page.hpp"
#include "ui/TextFit.hpp"
#include "ui/reader/ReaderModel.hpp"
#include "ui/reader/ReaderView.hpp"
#include "ui/reader/StripCanvas.hpp"
#include "ui/reader/StripModel.hpp"

using namespace brls::literals;
using namespace snx::ui;
namespace math = snx::core;
using math::Arrow;
using math::PageFit;
using math::ReadingDirection;

namespace
{

constexpr int64_t ZOOM_SETTLES  = 150; // ms without a change before a zoomed page is decoded again, sharper
constexpr int64_t FIRST_REPEAT  = 250;
constexpr int64_t NEXT_REPEAT   = 100;
constexpr int64_t SLIDER_RESTS  = 300; // ms without a change before the slider's page opens: those it passes aren't loaded
constexpr float DEAD_ZONE       = 0.15f;
const brls::ControllerButton DPAD[] = { brls::BUTTON_UP, brls::BUTTON_DOWN, brls::BUTTON_LEFT, brls::BUTTON_RIGHT };

int64_t now()
{
    return std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now().time_since_epoch()).count();
}

bool isDown(brls::ControllerButton button)
{
    return brls::Application::getControllerState().buttons[button] || script::holds(button);
}

bool handheld()
{
#ifdef __SWITCH__
    return appletGetOperationMode() == AppletOperationMode_Handheld;
#else
    return true;
#endif
}

size_t megabytesUsed()
{
#ifdef __SWITCH__
    return mallinfo().uordblks / 1048576;
#else
    const auto info = mallinfo2();
    return (info.uordblks + info.hblkhd) / 1048576;
#endif
}

// How one manga is read, if not as the settings say: the core keeps it as a number.
struct Own
{
    int64_t flags = 0;
    int direction() const { return static_cast<int>(flags & 3) - 1; } // -1: none
    // Above 4: copied from a Mihon backup by an older version, where these bits say something else.
    int fit() const { return (flags >> 2 & 7) > 4 ? -1 : static_cast<int>(flags >> 2 & 7) - 1; }
    // Nobody chose a strip, but its first page was one. So the next chapter opens as one at once.
    static constexpr int64_t TALL = 0x100;
    bool tall() const { return flags & TALL; }
    void setTall() { flags |= TALL; }
    // With a strip: one with gaps. Without: a mode of Mihon's that we only keep for a backup (reading_mode.rs).
    static constexpr int64_t OTHER = 0x200;
    // -1: as in the settings. The app then looks at the pages again.
    void setDirection(int d) { flags = (flags & ~(TALL | OTHER | 3)) | (d + 1); }
    // The reading modes as the settings count them: the directions, and 3 is a strip with gaps.
    int mode() const { return direction() == 2 && flags & OTHER ? 3 : direction(); }
    void setMode(int m)
    {
        setDirection(std::min(m, 2));
        if (m == 3)
            flags |= OTHER;
    }
    void setFit(int f) { flags = (flags & ~int64_t(7 << 2)) | int64_t(f + 1) << 2; }
};

class FromCore : public Backend
{
  public:
    Json manga;

    void pages(std::int64_t chapter, snx::net::CancelToken cancel, std::function<void(const ChapterPages&, const ReaderError&)> done) override
    {
        const uint64_t id = requests.send({ { "request", "pages" }, { "chapter", chapter } }, [this, cancel, done](const Json& event) {
            if (cancel.cancelled())
                return;
            ChapterPages list;
            if (event.value("event", "") != "pages")
                return done(list, { event.value("error", "source"), event.value("detail", "") });
            manga        = event["manga"];
            list.chapter = *read(event["chapter"]);
            list.previous = read(event["previous"]);
            list.next     = read(event["next"]);
            for (const auto& [chapter, json] : { std::pair { &list.previous, &event["previous"] }, std::pair { &list.next, &event["next"] } })
                if (*chapter)
                    (*chapter)->missing = !event["online"].get<bool>() && (*json)["download"] != "there";
            list.count    = event["count"];
            done(list, {});
        });
        if (id == 0)
            brls::sync([cancel, done] {
                if (!cancel.cancelled())
                    done({}, { "no_library", "" });
            });
    }
    std::string pageName(std::int64_t chapter, int index) override { return images::page(chapter, index); }
    void ahead(std::int64_t chapter, int from, int count) override
    {
        const std::array<std::int64_t, 3> now { chapter, from, count };
        if (now == wanted)
            return;
        wanted = now;
        // The core lets it take the place of the last one, and what both want goes on loading.
        if (count > 0)
            loading = requests.send({ { "request", "ahead" }, { "chapter", chapter }, { "from", from }, { "count", count } }, [](const Json&) {});
        else
            requests.cancel(loading);
    }
    void save(const Progress& p) override
    {
        core::log(fmt::format("progress: chapter {} page {}{}", p.chapter, p.page, p.finished ? ", finished" : ""));
        // It saves while closing.
        core::lasting().send({ { "request", "progress" }, { "chapter", p.chapter }, { "page", p.page }, { "finished", p.finished },
                         { "seconds", p.milliseconds / 1000.0 } },
            complain);
    }

  private:
    static std::optional<Chapter> read(const Json& json)
    {
        if (json.is_null())
            return std::nullopt;
        return Chapter { .id = json["id"], .name = json["name"], .read = json["read"], .lastPage = json["page"],
            .skipped = json.value("skipped", 0), .bookmark = json["bookmark"] };
    }

    core::Requests requests;
    std::array<std::int64_t, 3> wanted {};
    uint64_t loading = 0;
};

words::Problem problem(const ReaderError& error)
{
    return words::problem({ { "error", error.code }, { "detail", error.detail } });
}

words::Problem problem(const snx::image::ImageError& error)
{
    using Kind = snx::image::ImageErrorKind;
    switch (error.kind)
    {
        case Kind::Network:
            return problem(ReaderError { error.message, error.detail });
        case Kind::TooLarge:
            return { "reader/page_too_large"_i18n, "" };
        case Kind::Unsupported:
            return { "reader/page_unknown"_i18n, "" };
        case Kind::Corrupt:
            return { "reader/page_damaged"_i18n, "" };
        default:
            return { "reader/no_memory"_i18n, "" };
    }
}

std::string whole(const words::Problem& what)
{
    return what.detail.empty() ? what.title : what.title + "\n" + what.detail;
}

NVGcolor colorOf(math::ReaderBackground background)
{
    const int grey[] = { 0, 72, 255 };
    const int g      = grey[static_cast<int>(background)];
    return nvgRGB(g, g, g);
}

brls::Label* text(float size)
{
    auto* label = new brls::Label();
    label->setFontSize(size);
    label->setTextColor(nvgRGB(235, 235, 235));
    label->setAutoAnimate(false);
    return label;
}

void setShown(brls::View* view, bool shown)
{
    view->setVisibility(shown ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
}

class ReaderScreen : public brls::Activity
{
  public:
    explicit ReaderScreen(int64_t chapter)
        : first(chapter)
        , reader(settings::reader())
    {
    }
    ~ReaderScreen() override;

    brls::View* createContentView() override;
    void onContentAvailable() override;
    void onResume() override { brls::Application::giveFocus(view); }

  private:
    struct Hold
    {
        bool down = false, turned = false;
        int64_t repeat = 0;
    };

    void ask();
    void begin(int64_t chapter, int page);
    // Why this manga is a long strip, or nothing.
    const char* whyStrip() const;
    void setMode(int chosen);
    int generalMode() const { return reader.gaps ? 3 : static_cast<int>(reader.direction); }
    bool isWebtoon() const;
    bool gaps() const;
    void startStrip(int64_t chapter, int page, const char* why);
    void stopStrip();
    void checkShape();
    void changed();
    void updateMessage();
    void updateBars();
    void look();
    void useColors();
    void layout();
    void followScreen();
    // How the chapter goes on: to the right in a strip.
    ReadingDirection across() const { return strip || !model ? ReadingDirection::Vertical : model->direction(); }
    void turn(math::Side side)
    {
        if (!strip && model)
            turn(math::pageStep(side, model->direction()));
    }
    void turn(int by)
    {
        if (strip || !model)
            return;
        if (!view->goOn(by))
            step(by);
    }
    void step(int by);
    void retry();
    void openWeb();
    void close();
    void rotate();
    void settingsMenu();
    // Does something with the page that is shown. Of two side by side, the user says which.
    void withPage(std::function<void(int page)> run);
    void useAsCover(int page);
    void besideChapter(math::Side side);
    void bookmark();
    void slide(int page);
    void slideHeld();
    void endSlide();
    bool marked() const;
    int shownPage() const { return strip ? strip->page() : model->position(); }
    int pageCount() const { return strip ? strip->pageCount() : model->pageCount(); }
    void keep();
    void poll();
    void pollPages(float seconds);
    void pollStrip(float seconds);
    void pollStick(float seconds);
    void press(Arrow pressed, bool fresh, Hold& hold);
    void zoom(int by);
    void sharpen();
    void drawn();
    bool inUse() const { return !closing && isInside(brls::Application::getCurrentFocus(), view); }
    math::PointF stick() const;
    ReadingDirection direction() const { return own.direction() < 0 ? reader.direction : static_cast<ReadingDirection>(own.direction()); }
    bool decidesItself() const { return own.direction() < 0 && settings::get("reader_auto_strip", true).get<bool>(); }
    PageFit fit() const { return own.fit() < 0 ? reader.fit : static_cast<PageFit>(own.fit()); }
    const Chapter& chapter() const { return strip ? strip->chapter() : model->chapter(); }
    std::vector<std::string> stripText(int item);
    std::string skippedText(const Chapter& chapter);
    brls::Button* button(const std::string& label, std::function<void()> run);
    // For this manga alone: -1 is "as in the settings".
    void chooseOwn(const std::string& name, const std::vector<std::string>& values, int now, int general, std::function<void(int)> chosen);
    template <typename T>
    void choose(const std::string& name, const std::vector<std::string>& values, T now, std::function<void(T)> chosen);

    int64_t first;
    math::ReaderSettings reader;
    Own own;
    FromCore backend;
    snx::net::CancelToken opening;
    ReaderError openError;
    std::unique_ptr<ReaderModel> model;
    std::unique_ptr<StripModel> strip;
    std::unique_ptr<StripCanvas> canvas;

    ReaderView* view       = nullptr;
    brls::Box* message     = nullptr;
    brls::Label* title     = nullptr;
    brls::Label* detail    = nullptr;
    brls::Button* again    = nullptr;
    brls::Button* onTheWeb = nullptr;
    std::string failedWith; // the code of the error on the screen
    brls::Box* number      = nullptr;
    brls::Label* numberText = nullptr;
    brls::Box* top         = nullptr;
    brls::Label* name      = nullptr;
    brls::Label* book      = nullptr;
    brls::Box* bottom      = nullptr;
    brls::Label* where     = nullptr;
    PageSlider* slider     = nullptr;
    brls::Box* slideBox    = nullptr;
    brls::Box* bottomRows[2] = {};
    brls::Button* turnScreen = nullptr;
    brls::Button* mark       = nullptr;
    void fitButtons();
    std::map<brls::Button*, float> buttonFonts;
    brls::Button* beside[2]  = {}; // the chapter to the left, and to the right
    std::vector<brls::Button*> buttons;

    bool menu = false, closing = false, shapeChecked = false, inHand = true;
    Hold holds[4];
    // The menu's slider: the page it shows until that one opens (-1: the page on the screen), and the button that moves it.
    int slid = -1, slideHeldBy = 0;
    int64_t slidAt = 0, slideSince = 0, slideRepeat = 0;
    std::map<int64_t, bool> bookmarks; // what was changed here: the models keep what they were told
    int64_t lastFrame = -1;
    bool pushing = false, stickTurned = false, panning = false, edgeLeft = false, edgeRight = false;
    unsigned seenZoom = 0, usedZoom = 0;
    int64_t zoomSeen = 0;
    // The strip: held buttons ([0] along it, [1] sideways, when zoomed), and how long its view has stood still.
    int held[2]       = { 0, 0 };
    int64_t heldSince[2] = { 0, 0 };
    bool scrolling[2] = { false, false };
    bool stickScrolls = false;
    std::string stripView;
    int64_t stripViewSince = 0;
    // For the log: turns, and the longest between a press and the frame that shows a page that was ready.
    int64_t turnedAt = -1;
    bool turnedReady = false;
    int turns = 0, readyTurns = 0;
    int64_t slowest = 0;
    int stripFrames = 0, mostUploads = 0;
    std::string logged;
    int64_t loggedGap = 0; // the chapter behind it
    brls::Event<bool>::Subscription focusChange;
};

ReaderScreen::~ReaderScreen()
{
    brls::Application::getWindowFocusChangedEvent()->unsubscribe(focusChange);
    opening.cancel();
    view->onTap      = nullptr;
    view->onSwipe    = nullptr;
    view->onFrame    = nullptr;
    view->onDrawn    = nullptr;
    view->setStrip(nullptr);
    brls::Application::getPlatform()->disableScreenDimming(false);
}

brls::Button* ReaderScreen::button(const std::string& label, std::function<void()> run)
{
    auto* made = new brls::Button();
    made->setText(label);
    made->setHeight(72);
    made->registerClickAction([run](brls::View*) {
        brls::sync(run); // it may close this screen
        return true;
    });
    // Turned sideways, the view finds touched buttons itself.
    view->addButton(made, run);
    return made;
}

brls::View* ReaderScreen::createContentView()
{
    view = new ReaderView(images::textures());
    view->setWidth(brls::Application::contentWidth);
    view->setHeight(brls::Application::contentHeight);
    view->setMaxZoom(images::profile().maxZoom);
    view->play = [](const auto& image) {
        auto player = images::loader().play(image);
        if (player)
            player->onMoving = [] { core::log("reader: an animated page moves"); };
        return player;
    };
    brls::Box* overlay = view->overlay();

    message = new brls::Box(brls::Axis::COLUMN);
    message->setAlignItems(brls::AlignItems::CENTER);
    title  = text(26);
    detail = text(20);
    for (brls::Label* label : { title, detail })
    {
        label->setHorizontalAlign(brls::HorizontalAlign::CENTER);
        message->addView(label);
    }
    detail->setMarginTop(14);
    again = button("status/retry"_i18n, [this] { retry(); });
    again->setWidth(220);
    again->setMarginTop(28);
    message->addView(again);
    onTheWeb = button("web/in_reader"_i18n, [this] { openWeb(); });
    onTheWeb->setWidth(380);
    onTheWeb->setMarginTop(16);
    message->addView(onTheWeb);
    overlay->addView(message);

    const auto place = [overlay](brls::Box* box, bool atTop) {
        box->setPositionType(brls::PositionType::ABSOLUTE);
        box->setPositionLeft(0);
        atTop ? box->setPositionTop(0) : box->setPositionBottom(0);
        overlay->addView(box);
    };
    number = new brls::Box(brls::Axis::ROW);
    number->setJustifyContent(brls::JustifyContent::CENTER);
    number->setPaddingBottom(10);
    auto* pill = new brls::Box(brls::Axis::ROW);
    pill->setBackgroundColor(nvgRGBA(16, 16, 16, 180));
    pill->setCornerRadius(12);
    pill->setPadding(4, 14, 4, 14);
    numberText = text(18);
    pill->addView(numberText);
    number->addView(pill);
    place(number, false);

    const NVGcolor bar = nvgRGBA(16, 16, 16, 225);
    top                = new brls::Box(brls::Axis::ROW);
    top->setHeight(72);
    top->setAlignItems(brls::AlignItems::CENTER);
    top->setBackgroundColor(bar);
    auto* names = new brls::Box(brls::Axis::COLUMN);
    names->addView(name = text(22));
    names->addView(book = text(18));
    for (brls::Label* label : { name, book })
        label->setSingleLine(true);
    book->setTextColor(nvgRGB(175, 175, 182));
    top->addView(names);
    place(top, true);

    bottom = new brls::Box(brls::Axis::COLUMN);
    bottom->setBackgroundColor(bar);
    bottom->setPaddingTop(12);
    bottom->setPaddingBottom(12);
    for (brls::Box*& row : bottomRows)
    {
        row = new brls::Box(brls::Axis::ROW);
        row->setAlignItems(brls::AlignItems::CENTER);
        row->setJustifyContent(brls::JustifyContent::SPACE_BETWEEN);
        bottom->addView(row);
    }
    bottomRows[1]->setMarginTop(12);
    beside[0] = button("", [this] { besideChapter(math::Side::Left); });
    beside[1] = button("", [this] { besideChapter(math::Side::Right); });
    // The number above it belongs to what a finger may touch.
    slideBox = new brls::Box(brls::Axis::COLUMN);
    slideBox->setAlignItems(brls::AlignItems::CENTER);
    slideBox->setHeight(72);
    slideBox->addView(where = text(20));
    slideBox->addView(slider = new PageSlider());
    slider->setGrow(1);
    view->setSlider(slideBox, [this](float x) { slide(slider->pageAt(x)); });
    for (brls::View* v : std::initializer_list<brls::View*> { beside[0], slideBox, beside[1] })
        bottomRows[0]->addView(v);
    mark       = button("", [this] { bookmark(); });
    turnScreen = button("reader/rotate"_i18n, [this] { rotate(); });
    buttons    = { button("reader/close"_i18n, [this] { close(); }), mark, turnScreen, button("reader/settings_button"_i18n, [this] { settingsMenu(); }) };
    for (brls::Button* b : buttons)
        bottomRows[1]->addView(b);
    place(bottom, false);
    return view;
}

void ReaderScreen::onContentAvailable()
{
    const auto action = [this](brls::ControllerButton which, std::function<void()> run, bool repeats = false) {
        view->registerAction(
            "", which, [run](brls::View*) {
                run();
                return true;
            },
            true, repeats);
    };
    // The D-pad and the sticks are read once a frame (poll). Taken here, they don't move the focus.
    for (const auto which : { brls::BUTTON_NAV_LEFT, brls::BUTTON_NAV_RIGHT, brls::BUTTON_NAV_UP, brls::BUTTON_NAV_DOWN })
        action(which, [] {}, true);
    action(brls::BUTTON_LB, [this] { menu ? besideChapter(math::Side::Left) : turn(math::Side::Left); });
    action(brls::BUTTON_RB, [this] { menu ? besideChapter(math::Side::Right) : turn(math::Side::Right); });
    action(brls::BUTTON_RT, [this] { zoom(1); }, true);
    action(brls::BUTTON_LT, [this] { zoom(-1); }, true);
    const auto toggle = [this] {
        menu = !menu;
        endSlide();
        updateBars();
    };
    action(brls::BUTTON_A, toggle);
    action(brls::BUTTON_X, [this] { menu ? bookmark() : retry(); });
    action(brls::BUTTON_Y, [this] { web::helps(failedWith) ? openWeb() : rotate(); });
    action(brls::BUTTON_BACK, [this] { settingsMenu(); });
    action(brls::BUTTON_B, [this, toggle] { menu ? toggle() : close(); });

    view->onTap = [this, toggle](math::TapZone zone) {
        if (menu || zone == math::TapZone::Menu)
            return toggle();
        if (!strip)
            turn(model ? math::tapStep(zone, model->direction()) : 0);
        else if (!strip->retryNearest())
            canvas->glide(zone == math::TapZone::Back ? -1 : 1);
    };
    view->onSwipe = [this](math::Side side) { turn(side); };
    view->onFrame = [this] { poll(); };
    view->onDrawn = [this] { drawn(); };
    view->setKeepZoomOnTurn(reader.zoomOnTurn == math::ZoomOnTurn::Keep);
    view->setCrop(reader.crop);
    view->setStart(reader.start);
    view->setTapRules(touch_zones::chosen(false), touch_zones::chosen(true));
    useColors();
    images::loader().setGray(reader.gray);

    brls::Application::getPlatform()->disableScreenDimming(true);
    // HOME or sleep: save now.
    focusChange = brls::Application::getWindowFocusChangedEvent()->subscribe([this](bool focused) {
        if (focused)
            return;
        if (model)
            model->saveNow();
        if (strip)
            strip->saveNow();
    });
    look();
    view->setOrientation(view->orientation(), { brls::Application::contentWidth, brls::Application::contentHeight });
    layout();
    ask();
}

// The first answer says how this manga is read; only then it is known which of the two readers opens.
void ReaderScreen::ask()
{
    openError = {};
    updateMessage();
    updateBars();
    backend.pages(first, opening, [this](const ChapterPages& list, const ReaderError& error) {
        openError = error;
        if (error.code.empty())
        {
            own.flags = backend.manga["reader_flags"];
            begin(first, list.chapter.read ? 0 : list.chapter.lastPage);
            // Nothing on the screen says which buttons work. Once.
            if (!settings::get("reader_told", false).get<bool>())
            {
                settings::set("reader_told", true);
                popups::message("reader/how"_i18n);
            }
            // Or someone wonders later where their progress is.
            if (backend.manga["incognito"])
            {
                core::log("reader: incognito");
                popups::message("reader/incognito_note"_i18n);
            }
        }
        updateMessage();
    });
}

void ReaderScreen::begin(int64_t chapter, int page)
{
    ReaderOptions options = readerOptionsFrom(images::profile(), reader);
    options.clock         = now;
    model = std::make_unique<ReaderModel>(backend, images::loader(), direction(), fit(), options);
    model->setListener([this] { changed(); });
    followScreen();
    shapeChecked = !decidesItself();
    if (const char* why = whyStrip())
        startStrip(chapter, page, why);
    else
        model->open(chapter, page);
    changed();
}

// What the app sees by itself.
bool ReaderScreen::isWebtoon() const
{
    return own.tall() || math::looksLikeStrip(backend.manga["genres"].get<std::vector<std::string>>());
}

// A webtoon is one picture: gaps for all manga aren't meant for it.
bool ReaderScreen::gaps() const
{
    return own.direction() < 0 ? reader.gaps && !(decidesItself() && isWebtoon()) : own.mode() == 3;
}

const char* ReaderScreen::whyStrip() const
{
    if (direction() == ReadingDirection::Vertical)
        return "chosen";
    if (!decidesItself())
        return nullptr;
    if (own.tall())
        return "tall pages before";
    return isWebtoon() ? "tagged" : nullptr;
}

// What the user chose for this manga, or -1: as in the settings.
void ReaderScreen::setMode(int chosen)
{
    own.setMode(chosen);
    shapeChecked = !decidesItself();
    keep();
    const char* why = whyStrip();
    if (why && !strip)
        startStrip(model->chapter().id, std::clamp(model->position(), 0, std::max(0, model->pageCount() - 1)), why);
    else if (why)
        strip->setGaps(gaps());
    else
    {
        model->setDirection(direction());
        if (strip)
            stopStrip();
    }
}

// ---- The strip ----

void ReaderScreen::startStrip(int64_t chapter, int page, const char* why)
{
    model->park();
    StripOptions options = stripOptionsFrom(images::profile(), reader);
    options.gaps         = gaps();
    core::log(fmt::format("reader: a long strip{} ({})", options.gaps ? " with gaps" : "", why));
    options.clock        = now;
    strip                = std::make_unique<StripModel>(backend, images::loader(), options);
    canvas               = std::make_unique<StripCanvas>(*strip, images::textures(), images::profile().webtoonTilesAround);
    canvas->textFor      = [this](int item) { return stripText(item); };
    canvas->play         = view->play;
    view->setStrip(canvas.get());
    loggedGap = 0;
    look();
    strip->setListener([this] { changed(); });
    followScreen();
    strip->open(chapter, page);
}

void ReaderScreen::stopStrip()
{
    const int64_t chapter = strip->chapter().id;
    const int page        = std::max(0, strip->page());
    view->setStrip(nullptr);
    canvas.reset();
    strip.reset();
    followScreen();
    model->reopen(chapter, page);
}

// A first page much taller than wide: a webtoon that nobody tagged.
void ReaderScreen::checkShape()
{
    if (!shapeChecked && strip && strip->gaps() && strip->page() >= 0)
    {
        const ReaderPage& page = strip->pageAt(strip->layout().find(chapter().id, strip->page()));
        shapeChecked           = page.state == ReaderPage::State::Ready || page.state == ReaderPage::State::Failed;
        if (page.image && math::isStripPage(page.image->sourceSize()))
        {
            own.setTall();
            keep();
            core::log("reader: no gaps (tall pages)");
            strip->setGaps(false);
        }
        return;
    }
    if (shapeChecked || strip || model->state() != ReaderModel::State::Ready || !model->onPage())
        return;
    const ReaderPage& page = model->current();
    if (page.state != ReaderPage::State::Ready && page.state != ReaderPage::State::Failed)
        return;
    shapeChecked = true;
    if (page.image && math::isStripPage(page.image->sourceSize()))
    {
        own.setTall();
        keep();
        startStrip(model->chapter().id, model->position(), "tall pages");
    }
}

std::vector<std::string> ReaderScreen::stripText(int item)
{
    const auto nameOf = [this](int64_t id) {
        const Chapter* chapter = strip->chapterById(id);
        return chapter ? chapter->name : "";
    };
    const auto& place = strip->layout().item(item);
    if (place.kind == math::StripItemKind::Page)
    {
        const words::Problem what = problem(strip->pageAt(item).error);
        std::vector<std::string> lines { brls::getStr("reader/page_failed", place.page + 1), what.title };
        if (!what.detail.empty())
            lines.push_back(what.detail);
        lines.push_back("reader/touch_to_retry"_i18n);
        return lines;
    }
    const StripBand band = strip->band(item);
    std::vector<std::string> lines;
    lines.push_back(band.above ? brls::getStr("reader/finished", nameOf(band.above)) : "reader/no_previous"_i18n);
    const std::string waited = nameOf(item == 0 ? band.above : band.below);
    const Chapter* chapter = band.below ? strip->chapterById(band.below) : nullptr;
    const bool missing     = chapter && chapter->missing;
    if (band.edge == StripBand::Edge::Loading)
        lines.push_back(brls::getStr("reader/loading", waited));
    else if (band.edge == StripBand::Edge::Failed && !missing)
    {
        lines.push_back(brls::getStr("reader/chapter_failed", waited));
        lines.push_back(problem(band.error).title);
        lines.push_back("reader/touch_to_retry"_i18n);
    }
    else
        lines.push_back(band.below ? brls::getStr("reader/next", nameOf(band.below)) : "reader/no_next"_i18n);
    if (band.above && chapter && chapter->skipped > 0)
        lines.push_back(skippedText(*chapter));
    if (missing)
        lines.push_back("reader/missing"_i18n);
    if (missing && band.edge == StripBand::Edge::Failed)
        lines.push_back("reader/touch_to_retry"_i18n);
    return lines;
}

// How many chapters are missing before this one.
std::string ReaderScreen::skippedText(const Chapter& chapter)
{
    if (std::exchange(loggedGap, chapter.id) != chapter.id)
        core::log(fmt::format("reader: {} chapters missing {}", chapter.skipped, strip ? "in the strip" : "between pages"));
    return words::amount("reader/skipped", chapter.skipped);
}

// ---- What is shown ----

void ReaderScreen::changed()
{
    if (!model)
        return;
    checkShape();
    if (!strip)
    {
        const bool ready = model->ready();
        // The key tells a sharper picture of the same page from a new page. Each half of a double page is one of its own.
        std::string key = fmt::format("{}/{}/{}/{}", model->chapter().id, model->position(), model->split() ? model->half() : -1, model->partner());
        view->showPage(ready ? model->shownImage() : nullptr, model->look(), model->direction(), key, model->halfSide(),
            ready ? model->shownPartner() : nullptr, model->cameBack());
    }
    updateMessage();
    updateBars();
}

void ReaderScreen::updateMessage()
{
    std::string head, body;
    bool canRetry = false, waits = false;
    failedWith.clear();
    const auto say = [&](const ReaderError& error, const std::string& chapter) {
        failedWith                = error.code;
        const words::Problem what = problem(error);
        head                      = brls::getStr("reader/chapter_failed", chapter);
        body                      = whole(what);
        canRetry                  = true;
    };
    if (!model)
    {
        waits = openError.code.empty();
        if (!waits)
        {
            const words::Problem what = problem(openError);
            head                      = what.title;
            body                      = what.detail;
            canRetry                  = true;
            failedWith                = openError.code;
        }
    }
    else if (strip)
    {
        waits = strip->state() == StripModel::State::Loading;
        if (strip->state() == StripModel::State::Failed)
            say(strip->error(), chapter().name);
    }
    else if (model->state() == ReaderModel::State::Loading)
        waits = true;
    else if (model->state() == ReaderModel::State::Failed)
        say(model->error(), chapter().name);
    else if (!model->onPage())
    {
        const bool atStart  = model->position() < 0;
        const Chapter* then = atStart ? model->previousChapter() : model->nextChapter();
        head                = brls::getStr(atStart ? "reader/start_of" : "reader/finished", chapter().name);
        if (then)
            body = brls::getStr(atStart ? "reader/previous" : "reader/next", then->name) + (then->missing ? "\n" + "reader/missing"_i18n : "");
        else
            body = atStart ? "reader/no_previous"_i18n : "reader/no_next"_i18n;
        const Chapter& later = atStart || !then ? chapter() : *then;
        if (then && later.skipped > 0)
            body += "\n" + skippedText(later);
    }
    else if (model->current().state == ReaderPage::State::Failed || view->textureRefused())
    {
        head     = brls::getStr("reader/page_failed", model->position() + 1);
        body     = view->textureRefused() ? "reader/no_memory"_i18n : whole(problem(model->current().error));
        canRetry = !view->textureRefused();
    }
    else
        waits = !model->ready();

    const bool byWeb = web::helps(failedWith);
    if ((!canRetry && brls::Application::getCurrentFocus() == again) || (!byWeb && brls::Application::getCurrentFocus() == onTheWeb))
        brls::Application::giveFocus(view);
    setShown(message, !head.empty());
    title->setText(head);
    detail->setText(body);
    setShown(detail, !body.empty());
    setShown(again, canRetry);
    setShown(onTheWeb, byWeb);
    view->setSpinner(waits);
}

void ReaderScreen::updateBars()
{
    std::string count;
    if (strip && strip->page() >= 0)
        count = brls::getStr("reader/page_of", strip->page() + 1, strip->pageCount());
    else if (!strip && model && model->partner() >= 0)
        count = brls::getStr("reader/pages_of", model->position() + 1, model->partner() + 1, model->pageCount());
    else if (!strip && model && model->onPage())
        count = brls::getStr("reader/page_of", model->position() + 1, model->pageCount());
    if (model)
    {
        name->setText((marked() ? std::string(words::BOOKMARK) + " " : "") + chapter().name);
        const std::string title = backend.manga["title"];
        book->setText(backend.manga["incognito"] ? brls::getStr("manga/chapter_facts", "reader/incognito"_i18n, title) : title);
    }
    numberText->setText(count);
    if (menu && model)
    {
        const int pages = pageCount(), at = slid >= 0 ? slid : std::clamp(shownPage(), 0, std::max(0, pages - 1));
        slider->show(at, pages, across());
        where->setText(pages == 0 ? "" : slid >= 0 || count.empty() ? brls::getStr("reader/page_of", at + 1, pages) : count);
        mark->setText(marked() ? "reader/no_bookmark"_i18n : "reader/bookmark"_i18n);
        const auto of = [this](bool next) { return next ? (strip ? strip->nextChapter() : model->nextChapter()) : strip ? strip->previousChapter() : model->previousChapter(); };
        const bool upright = math::isPortrait(view->orientation());
        for (const auto side : { math::Side::Left, math::Side::Right })
        {
            const bool next = math::pageStep(side, across()) > 0;
            brls::Button* b = beside[side == math::Side::Right];
            b->setText(brls::getStr(side == math::Side::Left ? "reader/left_button" : "reader/right_button",
                upright ? (next ? "reader/next_chapter_short"_i18n : "reader/previous_chapter_short"_i18n)
                        : (next ? "reader/next_chapter"_i18n : "reader/previous_chapter"_i18n)));
            b->setAlpha(of(next) ? 1.0f : 0.35f); // borealis draws a disabled button like any other
        }
        fitButtons();
    }
    if (!menu && isInside(brls::Application::getCurrentFocus(), bottom))
        brls::Application::giveFocus(view);
    setShown(number, reader.showPageNumber && !menu && !count.empty());
    setShown(top, menu);
    setShown(bottom, menu);
    setShown(turnScreen, inHand);
    view->setDoubleTapWait(!menu);

    // One line for each place, for the log and for test scripts.
    std::string line = fmt::format("{}{} {}", strip ? "strip" : "page", menu ? " menu" : "", count);
    if (model && !count.empty() && line != logged)
        core::log("reader: " + (logged = line));
}

void ReaderScreen::look()
{
    view->setBackgroundColor(colorOf(reader.background));
    const NVGcolor color = reader.background == math::ReaderBackground::White ? nvgRGB(30, 30, 30) : nvgRGB(235, 235, 235);
    title->setTextColor(color);
    detail->setTextColor(color);
    if (canvas)
        canvas->setTextColor(color);
}

// White at full strength. Warm is a lamp's light, and red leaves the eyes used to the dark.
static NVGcolor tintOf(int tint, int percent)
{
    static const float TINTS[][3] = { { 1, 1, 1 }, { 1, 0.67f, 0.34f }, { 1, 0.2f, 0.12f }, { 0.5f, 0.9f, 0.5f }, { 0.45f, 0.68f, 1 } };
    const auto mixed              = [&](int i) { return 1 - (1 - TINTS[tint][i]) * percent / 100.0f; };
    return nvgRGBf(mixed(0), mixed(1), mixed(2));
}

void ReaderScreen::useColors()
{
    view->setDim(reader.dim / 100.0f);
    view->setTint(tintOf(reader.tint, reader.tintStrength));
    view->setInverted(reader.inverted);
}

static constexpr float buttonWidth(bool upright) { return upright ? 162 : 200; }
static constexpr float chapterButtonWidth(bool upright) { return upright ? 162 : 240; }

// Smaller letters where a language has longer words: a button can't take two lines.
void ReaderScreen::fitButtons()
{
    static const float usual = brls::Application::getStyle()["brls/button/text_size"];
    const bool upright       = math::isPortrait(view->orientation());
    const auto fit           = [this](brls::Button* button, float width) {
        float size = usual;
        while (size > 11 && snx::ui::textWidth(button->getText(), brls::Application::getDefaultFont(), size) > width - 16)
            size -= 1;
        // Setting it lays out the whole screen.
        if (float& now = buttonFonts.try_emplace(button, usual).first->second; now != size)
            button->setFontSize(now = size);
    };
    for (brls::Button* button : buttons)
        fit(button, buttonWidth(upright));
    for (brls::Button* button : beside)
        fit(button, chapterButtonWidth(upright));
}

void ReaderScreen::layout()
{
    const math::SizeF screen = view->readerScreen();
    const bool upright       = math::isPortrait(view->orientation());
    const float side         = upright ? 16 : 32;
    const float width        = std::min(800.0f, screen.width - 80);
    for (brls::View* v : std::initializer_list<brls::View*> { message, title, detail })
        v->setWidth(width);
    for (brls::Box* bar : { top, bottom })
    {
        bar->setWidth(screen.width);
        bar->setPaddingLeft(side);
        bar->setPaddingRight(side);
    }
    number->setWidth(screen.width);
    for (brls::Label* label : { name, book })
        label->setWidth(screen.width - 2 * side);
    for (brls::Button* b : buttons)
        b->setWidth(buttonWidth(upright));
    const float chapterWidth = chapterButtonWidth(upright);
    for (brls::Button* b : beside)
        b->setWidth(chapterWidth);
    for (brls::Box* row : bottomRows)
        row->setWidth(screen.width - 2 * side);
    slideBox->setWidth(screen.width - 2 * side - 2 * chapterWidth - 40);
    slider->setWidth(screen.width - 2 * side - 2 * chapterWidth - 40);
    fitButtons();
}

// How the console is held, and whether it is in the dock, can change at any time.
void ReaderScreen::followScreen()
{
    inHand           = handheld();
    const auto shown = math::effectiveOrientation(reader.orientation, inHand);
    if (shown != view->orientation())
    {
        if (isInside(brls::Application::getCurrentFocus(), view))
            brls::Application::giveFocus(view);
        view->setOrientation(shown, { brls::Application::contentWidth, brls::Application::contentHeight });
        layout();
        updateBars();
    }
    const auto pixels = math::readerScreen(shown,
        math::ImageSize { static_cast<int>(brls::Application::windowWidth), static_cast<int>(brls::Application::windowHeight) });
    if (pixels.width <= 0 || pixels.height <= 0)
        return;
    if (strip)
    {
        const math::SizeF units = view->readerScreen();
        strip->setScreen({ static_cast<int>(std::lround(units.width)), static_cast<int>(std::lround(units.height)) }, pixels, shown);
    }
    else if (model)
        model->setScreen(pixels, shown);
}

// ---- What the user does ----

void ReaderScreen::step(int by)
{
    const int64_t started = now();
    if (!model->step(by))
        return;
    turnedAt    = started;
    turnedReady = model->ready();
}

void ReaderScreen::retry()
{
    brls::Application::giveFocus(view);
    if (!model)
    {
        if (!openError.code.empty())
            ask();
    }
    else if (strip)
        strip->state() == StripModel::State::Failed ? strip->retry() : void(strip->retryNearest());
    else
    {
        model->retry();
        model->retryPage();
    }
}

// For a chapter that is no pictures, such as a video, or that its site shows only to a browser.
void ReaderScreen::openWeb()
{
    web::open({ { "chapter", model ? chapter().id : first } }, failedWith == "login", [this] { retry(); });
}

void ReaderScreen::close()
{
    if (closing)
        return;
    closing = true;
    if (model)
        model->saveNow();
    if (strip)
        strip->saveNow();
    if (turns)
        core::log(fmt::format("reader: {} turns, {} to pages that were ready, {} ms at most", turns, readyTurns, slowest));
    if (stripFrames)
        core::log(fmt::format("reader: {} frames of the strip, {} tiles uploaded in one at most", stripFrames, mostUploads));
    core::lasting().send({ { "request", "reading_ended" } }, complain);
    core::log(fmt::format("reader closed, {} MB in use, {} MB of pictures", megabytesUsed(), images::textures().used() / 1048576));
    brls::Application::popActivity();
}

void ReaderScreen::rotate()
{
    if (!inHand)
        return;
    reader.orientation = math::quickRotate(reader.orientation, reader.lastPortrait);
    if (math::isPortrait(reader.orientation))
        reader.lastPortrait = reader.orientation;
    settings::set("reader_orientation", static_cast<int>(reader.orientation));
    settings::set("reader_last_portrait", static_cast<int>(reader.lastPortrait));
    followScreen();
}

void ReaderScreen::keep()
{
    core::lasting().send({ { "request", "flags" }, { "manga", backend.manga["id"] }, { "reader", own.flags } }, complain);
}

static std::string valueOf(const std::string& name, const std::vector<std::string>& values, int which)
{
    return brls::getStr("settings/" + name + "/" + values[static_cast<size_t>(which)]);
}

template <typename T>
void ReaderScreen::choose(const std::string& name, const std::vector<std::string>& values, T now, std::function<void(T)> chosen)
{
    std::vector<std::string> labels;
    for (const std::string& value : values)
        labels.push_back(brls::getStr("settings/" + name + "/" + value));
    popups::choose(brls::getStr("settings/" + name + "/title"), labels, static_cast<int>(now), [this, name, chosen](int which) {
        chosen(static_cast<T>(which));
        changed();
    });
}

void ReaderScreen::chooseOwn(const std::string& name, const std::vector<std::string>& values, int now, int general, std::function<void(int)> chosen)
{
    std::vector<std::string> labels { brls::getStr("reader/as_in_settings", valueOf(name, values, general)) };
    for (const std::string& value : values)
        labels.push_back(brls::getStr("settings/" + name + "/" + value));
    popups::choose(brls::getStr("settings/" + name + "/title"), labels, now + 1, [this, chosen](int which) {
        chosen(which - 1);
        changed();
    });
}

// L and R in the menu. Which chapter that is, the core says, as when reading over the end (D32).
void ReaderScreen::besideChapter(math::Side side)
{
    if (!model)
        return;
    slid = -1;
    if (canvas)
        canvas->scroll(0); // a glide would go on in the next chapter
    const int by = math::pageStep(side, across());
    if (strip ? strip->openBeside(by) : model->openBeside(by))
        core::log(fmt::format("read chapter {}", chapter().id));
}

bool ReaderScreen::marked() const
{
    const auto changed = bookmarks.find(chapter().id);
    return changed == bookmarks.end() ? chapter().bookmark : changed->second;
}

void ReaderScreen::bookmark()
{
    if (!model || chapter().id == 0)
        return;
    const int64_t id = chapter().id;
    const bool on    = !marked();
    bookmarks[id]    = on;
    core::log(fmt::format("bookmark: chapter {} {}", id, on ? "on" : "off"));
    core::lasting().send({ { "request", "bookmark" }, { "chapters", { id } }, { "on", on } }, complain);
    updateBars();
}

void ReaderScreen::slide(int page)
{
    if (!model || pageCount() == 0)
        return;
    slid   = std::clamp(page, 0, pageCount() - 1);
    slidAt = now();
    updateBars();
}

// Left and right on the D-pad while the menu is open. Held for long, in bigger steps.
void ReaderScreen::slideHeld()
{
    int by = 0;
    for (int i = 0; i < 4; i++)
        if (isDown(DPAD[i]))
            if (const auto side = math::arrowSide(math::readerArrow(view->orientation(), static_cast<Arrow>(i))))
                by = math::pageStep(*side, across());
    const int64_t time = now();
    if (by != slideHeldBy)
        slideSince = slideRepeat = time;
    slideHeldBy = by;
    if (by == 0 || time < slideRepeat)
        return;
    slideRepeat    = time + (time == slideSince ? FIRST_REPEAT : NEXT_REPEAT);
    const int step = time - slideSince < 2000 ? 1 : std::max(1, pageCount() / 40);
    slide((slid >= 0 ? slid : shownPage()) + by * step);
}

void ReaderScreen::endSlide()
{
    const int page = std::exchange(slid, -1);
    if (page < 0 || page >= pageCount())
        return;
    if (canvas)
        canvas->scroll(0);
    strip ? strip->goTo(page) : model->goTo(page);
    updateBars();
}

void ReaderScreen::withPage(std::function<void(int page)> run)
{
    const int page = shownPage(), beside = strip ? -1 : model->partner();
    if (beside < 0)
        return run(page);
    popups::choose("reader/which_page"_i18n, { brls::getStr("reader/page", page + 1), brls::getStr("reader/page", beside + 1) }, -1,
        [run, page, beside](int which) { run(which == 0 ? page : beside); });
}

void ReaderScreen::useAsCover(int page)
{
    const int64_t manga = backend.manga["id"];
    core::lasting().send({ { "request", "set_cover" }, { "manga", manga }, { "chapter", chapter().id }, { "index", page } }, [manga](const Json& event) {
        if (failed(event))
            return complain(event);
        images::coverChanged(manga);
        popups::message("manga/cover_changed"_i18n);
    });
}

void ReaderScreen::settingsMenu()
{
    if (!model)
        return;
    brls::Application::giveFocus(view);
    static const std::vector<std::string> MODES = { "left_to_right", "right_to_left", "vertical", "vertical_gaps" }, FITS = { "screen", "width", "height", "original" },
                                          TINTS = { "none", "warm", "red", "green", "blue" }, SPLITS = { "portrait", "always", "never", "turn_left", "turn_right", "enlarge" }, ZOOMS = { "reset", "keep" },
                                          BACKGROUNDS = { "black", "gray", "white" }, STARTS = { "direction", "left", "right", "middle" },
                                          WIDTHS = { "half", "three_quarters", "full" };
    std::vector<popups::Row> rows;
    const auto heading = [&rows](const std::string& text) { rows.push_back({ text, "", nullptr }); };
    // One of several values, for all manga.
    const auto value = [&rows](const std::string& name, const std::vector<std::string>& values, auto now, std::function<void()> run) {
        rows.push_back({ brls::getStr("settings/" + name + "/title"), valueOf(name, values, static_cast<int>(now)), std::move(run) });
    };
    const auto toggle = [this, &rows](const std::string& name, bool& on, std::function<void()> changed) {
        rows.push_back({ brls::getStr("settings/" + name), on ? "hints/on"_i18n : "hints/off"_i18n, [name, &on, changed] {
                            settings::set(name, on = !on);
                            changed();
                        } });
    };

    if (shownPage() >= 0 && shownPage() < pageCount())
    {
        heading("reader/this_page"_i18n);
        rows.push_back({ "reader/save_page"_i18n, "", [this] {
                            withPage([this](int page) { CoverScreen::save({ { "request", "save_page" }, { "chapter", chapter().id }, { "index", page } }); });
                        } });
        rows.push_back({ "reader/as_cover"_i18n, "", [this] { withPage([this](int page) { useAsCover(page); }); } });
    }
    heading("reader/this_manga"_i18n);
    // A strip that nobody chose: the app saw that the pages are tall.
    const bool byItself = own.direction() < 0 && strip && generalMode() != (strip->gaps() ? 3 : 2);
    const auto general  = [](const std::string& value) { return brls::getStr("reader/from_settings", value); };
    const std::string mode = byItself ? brls::getStr("reader/automatic", valueOf("reader_direction", MODES, 2))
        : own.direction() < 0         ? general(valueOf("reader_direction", MODES, generalMode()))
                                      : valueOf("reader_direction", MODES, own.mode());
    rows.push_back({ "settings/reader_direction/title"_i18n, mode, [this] {
                        chooseOwn("reader_direction", MODES, own.mode(), generalMode(), [this](int chosen) { setMode(chosen); });
                    } });
    if (!strip)
        rows.push_back({ "settings/reader_fit/title"_i18n,
            own.fit() < 0 ? general(valueOf("reader_fit", FITS, static_cast<int>(reader.fit))) : valueOf("reader_fit", FITS, own.fit()), [this] {
                chooseOwn("reader_fit", FITS, own.fit(), static_cast<int>(reader.fit), [this](int chosen) {
                    own.setFit(chosen);
                    keep();
                    model->setFit(fit());
                });
            } });

    heading("reader/all_manga"_i18n);
    // One of some numbers of percent. 0 is "Off".
    const auto percent = [this, &rows](const std::string& name, const std::vector<int>& steps, int& now) {
        std::vector<std::string> labels;
        for (const int step : steps)
            labels.push_back(step ? brls::getStr("reader/percent", step) : "hints/off"_i18n);
        const auto at = std::max<std::ptrdiff_t>(0, std::find(steps.begin(), steps.end(), now) - steps.begin()) % static_cast<std::ptrdiff_t>(steps.size());
        rows.push_back({ brls::getStr("settings/" + name), labels[at], [this, name, labels, steps, at, &now] {
                            popups::choose(brls::getStr("settings/" + name), labels, static_cast<int>(at), [this, name, steps, &now](int which) {
                                settings::set(name, now = steps[which]);
                                useColors();
                            });
                        } });
    };
    percent("reader_dim", { 0, 20, 40, 60, 80 }, reader.dim);
    value("reader_tint", TINTS, reader.tint, [this] {
        choose<int>("reader_tint", TINTS, reader.tint, [this](int chosen) {
            settings::set("reader_tint", reader.tint = chosen);
            useColors();
        });
    });
    if (reader.tint)
        percent("reader_tint_strength", { 25, 50, 75, 100 }, reader.tintStrength);
    toggle("reader_gray", reader.gray, [this] {
        images::loader().setGray(reader.gray);
        strip ? strip->reload() : model->reload();
    });
    toggle("reader_inverted", reader.inverted, [this] { useColors(); });
    if (strip)
    {
        value("reader_strip_width", WIDTHS, reader.stripWidth, [this] {
            choose<math::StripWidth>("reader_strip_width", WIDTHS, reader.stripWidth, [this](math::StripWidth chosen) {
                settings::set("reader_strip_width", static_cast<int>(reader.stripWidth = chosen));
                strip->setStripWidth(chosen);
            });
        });
        toggle("reader_strip_crop", reader.stripCrop, [this] { strip->setCrop(reader.stripCrop); });
    }
    else
    {
        toggle("reader_two_pages", reader.twoPages, [this] { model->setTwoPages(reader.twoPages); });
        toggle("reader_crop", reader.crop, [this] { view->setCrop(reader.crop); });
        value("reader_split", SPLITS, reader.splitSpreads, [this] {
            choose<math::SpreadSplit>("reader_split", SPLITS, reader.splitSpreads, [this](math::SpreadSplit chosen) {
                settings::set("reader_split", static_cast<int>(reader.splitSpreads = chosen));
                model->setSpreadSplit(chosen);
            });
        });
        value("reader_start", STARTS, reader.start, [this] {
            choose<math::PageStart>("reader_start", STARTS, reader.start, [this](math::PageStart chosen) {
                settings::set("reader_start", static_cast<int>(reader.start = chosen));
                view->setStart(chosen);
            });
        });
        value("reader_zoom_on_turn", ZOOMS, reader.zoomOnTurn, [this] {
            choose<math::ZoomOnTurn>("reader_zoom_on_turn", ZOOMS, reader.zoomOnTurn, [this](math::ZoomOnTurn chosen) {
                settings::set("reader_zoom_on_turn", static_cast<int>(reader.zoomOnTurn = chosen));
                view->setKeepZoomOnTurn(chosen == math::ZoomOnTurn::Keep);
            });
        });
    }
    rows.push_back({ strip ? "settings/reader_strip_touch"_i18n : "settings/reader_touch/title"_i18n, touch_zones::name(touch_zones::chosen(strip != nullptr)), [this] {
                        touch_zones::choose(strip != nullptr, [this] { view->setTapRules(touch_zones::chosen(false), touch_zones::chosen(true)); });
                    } });
    value("reader_background", BACKGROUNDS, reader.background, [this] {
        choose<math::ReaderBackground>("reader_background", BACKGROUNDS, reader.background, [this](math::ReaderBackground chosen) {
            settings::set("reader_background", static_cast<int>(reader.background = chosen));
            look();
        });
    });
    toggle("reader_page_number", reader.showPageNumber, [this] { updateBars(); });
    toggle("reader_between", reader.between, [this] {
        model->setBetween(reader.between);
        if (strip)
            strip->setBetween(reader.between);
    });
    popups::menu("reader/settings"_i18n, std::move(rows));
}

// ---- Every frame ----

void ReaderScreen::poll()
{
    const int64_t time  = now();
    const float seconds = lastFrame < 0 ? 0 : static_cast<float>(std::min<int64_t>(time - lastFrame, 50)) / 1000;
    lastFrame           = time;
    followScreen();
    if (!model)
        return;
    if (menu && inUse())
        slideHeld();
    if (slid >= 0 && !view->sliding() && time - slidAt >= SLIDER_RESTS)
        endSlide();
    if (strip)
    {
        if (inUse())
            pollStrip(seconds);
        else
            held[0] = held[1] = 0;
        strip->onFrame();
    }
    else
    {
        if (inUse())
            pollPages(seconds);
        model->onFrame();
    }
    sharpen();
}

void ReaderScreen::pollPages(float seconds)
{
    const int64_t time = now();
    for (int i = 0; i < 4; i++)
    {
        Hold& hold = holds[i];
        const bool slides = menu && math::arrowSide(math::readerArrow(view->orientation(), static_cast<Arrow>(i)));
        if (!isDown(DPAD[i]) || slides)
        {
            hold = Hold {};
            continue;
        }
        const bool fresh = !hold.down;
        if (!fresh && time < hold.repeat)
            continue;
        hold.down   = true;
        hold.repeat = time + (fresh ? FIRST_REPEAT : NEXT_REPEAT);
        press(static_cast<Arrow>(i), fresh, hold);
    }
    pollStick(seconds);
}

// Zoomed, the D-pad moves over the page, and only a new press at its edge turns. Holding never turns more than one page.
void ReaderScreen::press(Arrow pressed, bool fresh, Hold& hold)
{
    if (hold.turned)
        return;
    const Arrow arrow = math::readerArrow(view->orientation(), pressed);
    const bool zoomed = math::isZoomed(view->zoom());
    switch (math::arrowEffect(arrow, zoomed, view->canMove(arrow), fresh))
    {
        case math::ArrowEffect::Turn:
            hold.turned = true;
            turn(*math::arrowSide(arrow));
            break;
        case math::ArrowEffect::Move:
            if (zoomed)
                view->glideBy(math::arrowMove(arrow, view->readerScreen()));
            else
                view->scrollBy(view->readerScreen().height * (arrow == Arrow::Up ? -0.5f : 0.5f));
            break;
        case math::ArrowEffect::Nothing:
            break;
    }
}

// Either stick, whichever is pushed further.
math::PointF ReaderScreen::stick() const
{
    const auto& state = brls::Application::getControllerState();
    const math::PointF left { state.axes[brls::LEFT_X], state.axes[brls::LEFT_Y] };
    const math::PointF right { state.axes[brls::RIGHT_X], state.axes[brls::RIGHT_Y] };
    return math::readerStick(view->orientation(), std::hypot(left.x, left.y) >= std::hypot(right.x, right.y) ? left : right);
}

void ReaderScreen::pollStick(float seconds)
{
    const math::PointF push = stick();
    if (std::hypot(push.x, push.y) <= DEAD_ZONE)
    {
        if (panning)
            view->finishPan();
        pushing = panning = stickTurned = false;
        return;
    }
    if (stickTurned)
        return;
    if (!pushing)
    {
        pushing   = true;
        edgeLeft  = !view->canMove(Arrow::Left);
        edgeRight = !view->canMove(Arrow::Right);
    }
    const bool zoomed = math::isZoomed(view->zoom());
    const auto arrow  = math::stickArrow(push);
    const auto side   = arrow ? math::arrowSide(*arrow) : std::nullopt;
    if (side && (!zoomed || (*side == math::Side::Left ? edgeLeft : edgeRight)))
    {
        stickTurned = true;
        return turn(*side);
    }
    const math::PointF by = zoomed ? push : math::PointF { 0, push.y };
    if (view->panBy(math::stickMove(by, view->readerScreen(), seconds, 0.6f, DEAD_ZONE)))
        panning = true;
}

void ReaderScreen::pollStrip(float seconds)
{
    const int64_t time    = now();
    const bool zoomed     = math::isZoomed(canvas->zoom());
    const double height   = strip->layout().viewHeight();
    const double width    = strip->units().width;
    int wanted[2]         = { 0, 0 };
    for (int i = 0; i < 4; i++)
    {
        if (!isDown(DPAD[i]))
            continue;
        const Arrow arrow = math::readerArrow(view->orientation(), static_cast<Arrow>(i));
        if (arrow == Arrow::Up || arrow == Arrow::Down)
            wanted[0] = arrow == Arrow::Up ? -1 : 1;
        else if (zoomed && !menu)
            wanted[1] = arrow == Arrow::Left ? -1 : 1;
    }
    if (!menu && isDown(brls::BUTTON_LB))
        wanted[0] = -1;
    if (!menu && isDown(brls::BUTTON_RB))
        wanted[0] = 1;
    for (int way = 0; way < 2; way++)
    {
        if (wanted[way] != held[way])
        {
            if (scrolling[way])
                canvas->finishScroll();
            scrolling[way] = false;
            held[way]      = wanted[way];
            heldSince[way] = time;
            if (wanted[way])
                way == 0 ? canvas->glide(wanted[way]) : canvas->glideSideways(wanted[way]);
        }
        else if (wanted[way] && time - heldSince[way] >= math::kStripHoldMs)
        {
            scrolling[way]  = true;
            const double by = wanted[way] * math::stripHoldScroll(way == 0 ? height : width, seconds);
            way == 0 ? canvas->scroll(by) : canvas->panBy(by);
        }
    }
    const math::PointF push = stick();
    const double dy         = math::stripStickScroll(push.y, height, seconds, DEAD_ZONE);
    const double dx         = zoomed ? math::stripStickScroll(push.x, width, seconds, DEAD_ZONE) : 0.0;
    if (dy != 0)
        canvas->scroll(dy);
    if (dx != 0)
        canvas->panBy(dx);
    if (stickScrolls && dy == 0 && dx == 0)
        canvas->finishScroll();
    stickScrolls = dy != 0 || dx != 0;
}

void ReaderScreen::zoom(int by)
{
    if (canvas)
        canvas->zoomStep(by);
    else if (view->hasPage())
        view->zoomStep(by);
}

// Once zoom and place have stood still for a moment, what is on screen is decoded again for them.
void ReaderScreen::sharpen()
{
    const int64_t time = now();
    if (strip)
    {
        const std::string place = fmt::format("{:.3f}/{:.0f}/{:.0f}", canvas->zoom(), strip->layout().top(), canvas->left());
        if (place != stripView)
        {
            stripView      = place;
            stripViewSince = time;
        }
        const bool still = !view->pinching() && !canvas->moving() && !held[0] && !held[1] && !stickScrolls;
        if (still && time - stripViewSince >= ZOOM_SETTLES)
            strip->sharpenOnScreen();
        return;
    }
    // Each new page too, when its borders are cut off: the rest is drawn bigger.
    const unsigned zoomed = view->zoomRevision() + (reader.crop ? view->pageRevision() : 0);
    if (zoomed != seenZoom)
    {
        seenZoom = zoomed;
        zoomSeen = time;
    }
    if (seenZoom != usedZoom && !view->pinching() && time - zoomSeen >= ZOOM_SETTLES)
    {
        usedZoom = seenZoom;
        model->setPageZoom(view->zoom() * view->cropScale());
    }
}

void ReaderScreen::drawn()
{
    if (strip && canvas->ready())
    {
        // Whatever is on the screen when the strip opens has to be uploaded at once; that doesn't count.
        if (++stripFrames > 60)
            mostUploads = std::max(mostUploads, canvas->uploads());
    }
    if (turnedAt < 0)
        return;
    turns++;
    if (turnedReady)
    {
        readyTurns++;
        slowest = std::max(slowest, now() - turnedAt);
    }
    if (turns % 100 == 0)
        core::log(fmt::format("reader: turn {}, {} MB in use", turns, megabytesUsed()));
    turnedAt = -1;
}

} // namespace

void openReader(int64_t chapter)
{
    core::log("read chapter " + std::to_string(chapter));
    brls::Application::pushActivity(new ReaderScreen(chapter), brls::TransitionAnimation::NONE);
}
