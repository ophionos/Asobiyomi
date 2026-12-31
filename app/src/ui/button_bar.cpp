#include "button_bar.hpp"

#include <algorithm>
#include <chrono>
#include <set>

#include "ui/TextFit.hpp"
#include "words.hpp"

using namespace brls::literals;

// How large the buttons are. The bar takes the first size at which all of them fit: some languages need far more room than English.
struct Size
{
    float text, side;
};
static constexpr Size SIZES[] = { { 21.5f, 16 }, { 21.5f, 11 }, { 19, 9 }, { 17, 7 }, { 15, 6 } };
static constexpr float ICON = 1.186f, GAP = 8;
// The bar without its edges, and without the battery, the network and the clock.
static constexpr float ROOM = 1015;

class ButtonBar::Button : public brls::Box
{
  public:
    Button()
        : Box(brls::Axis::ROW)
    {
        setAlignItems(brls::AlignItems::CENTER);
        setCornerRadius(6);
        setFocusable(false);
        for (auto* label : { icon = new brls::Label(), text = new brls::Label() })
            addView(label);
        for (auto* label : { icon, text })
            label->setSingleLine(true);
        text->setMarginLeft(GAP);
        resize(SIZES[0]);
        addGestureRecognizer(new brls::TapGestureRecognizer(this, [this] {
            // The action may close the screen, and this with it.
            const auto now = action;
            if (enabled && now->getButton() != brls::BUTTON_A)
                now->getActionListener()(this);
        }));
    }

    void show(std::shared_ptr<brls::Action> action)
    {
        this->action = std::move(action);
        put(icon, brls::Hint::getKeyIcon(static_cast<brls::ControllerButton>(this->action->getButton())));
        put(text, this->action->getHintText());
        enabled          = this->action->isAvailable() && !brls::Application::isInputBlocks();
        const auto color = brls::Application::getTheme()[enabled ? "brls/text" : "brls/text_disabled"];
        icon->setTextColor(color);
        text->setTextColor(color);
    }

    float widthAt(const Size& size) const
    {
        const auto width = [](brls::Label* label, float font) { return snx::ui::textWidth(label->getFullText(), label->getFont(), font); };
        return width(icon, size.text * ICON) + GAP + width(text, size.text) + 2 * size.side;
    }

    void resize(const Size& size)
    {
        if (now == size.side)
            return;
        now = size.side;
        setPadding(4, size.side, 4, size.side);
        icon->setFontSize(size.text * ICON);
        text->setFontSize(size.text);
    }

  private:
    // Setting a text lays out the whole screen, also when it is the same one.
    static void put(brls::Label* label, const std::string& text)
    {
        if (label->getFullText() != text)
            label->setText(text);
    }

    std::shared_ptr<brls::Action> action;
    bool enabled = false;
    float now    = 0;
    brls::Label *icon, *text;
};

ButtonBar::ButtonBar()
    : Box(brls::Axis::ROW)
{
    // The bar around it runs from right to left.
    setDirection(brls::Direction::LEFT_TO_RIGHT);
    // borealis's keyboard on a PC writes these into its layout. Unknown, they would end the app.
    for (const char* name : { "allowAButtonTouch", "forceShown", "addBaseAction" })
        registerBoolXMLAttribute(name, [](bool) {});
    subscription = brls::Application::getGlobalHintsUpdateEvent()->subscribe([this] { update(); });
}

ButtonBar::~ButtonBar()
{
    brls::Application::getGlobalHintsUpdateEvent()->unsubscribe(subscription);
}

// borealis's bar below the screen, with a clock that shows no seconds: they draw the eye.
class Footer : public brls::BottomBar
{
  public:
    Footer()
    {
        // Never on two lines, however full the bar is.
        static_cast<brls::Label*>(getView("brls/hints/time"))->setSingleLine(true);
        getView("brls/hints/time")->getParent()->setShrink(0);
    }

    void draw(NVGcontext* vg, float x, float y, float width, float height, brls::Style style, brls::FrameContext* ctx) override
    {
        const auto now         = std::chrono::system_clock::now().time_since_epoch();
        const std::string text = words::time(std::chrono::duration_cast<std::chrono::milliseconds>(now).count());
        // Setting a text lays out the whole screen.
        if (text != shown)
            static_cast<brls::Label*>(getView("brls/hints/time"))->setText(shown = text);
        // Not BottomBar's own, which writes the seconds.
        Box::draw(vg, x, y, width, height, style, ctx);
    }

  private:
    std::string shown;
};

void ButtonBar::use()
{
    brls::Application::registerXMLView("brls:BottomBar", [] { return new Footer(); });
    brls::Application::registerXMLView("brls:Hints", [] { return new ButtonBar(); });
}

// + first, B and A last.
static int place(const std::shared_ptr<brls::Action>& action)
{
    switch (action->getButton())
    {
        case brls::BUTTON_START:
            return 0;
        case brls::BUTTON_B:
            return 2;
        case brls::BUTTON_A:
            return 3;
        default:
            return 1;
    }
}

void ButtonBar::update()
{
    if (!brls::Application::getCurrentFocus())
        return;
    // The view with the focus decides first, then those around it.
    std::set<int> seen;
    std::vector<std::shared_ptr<brls::Action>> actions;
    for (brls::View* view = brls::Application::getCurrentFocus(); view; view = view->getParent())
        for (const auto& action : view->getActions())
            if (action->getType() == brls::ACTION_GAMEPAD && !action->isHidden() && seen.insert(action->getButton()).second)
                actions.push_back(action);
    if (!seen.count(brls::BUTTON_A))
        actions.push_back(std::make_shared<brls::GamepadAction>(brls::BUTTON_A, 0, "hints/ok"_i18n, false, false, false, brls::SOUND_NONE, nullptr));
    std::stable_sort(actions.begin(), actions.end(), [](const auto& a, const auto& b) { return place(a) < place(b); });

    while (buttons.size() > actions.size())
    {
        removeView(buttons.back());
        buttons.pop_back();
    }
    while (buttons.size() < actions.size())
    {
        buttons.push_back(new Button());
        addView(buttons.back());
    }
    for (size_t i = 0; i < actions.size(); ++i)
        buttons[i]->show(actions[i]);
    const Size* size = std::begin(SIZES);
    const auto fit   = [&] {
        float all = 0;
        for (const Button* button : buttons)
            all += button->widthAt(*size);
        return all <= ROOM;
    };
    while (size + 1 != std::end(SIZES) && !fit())
        ++size;
    for (Button* button : buttons)
        button->resize(*size);
}
