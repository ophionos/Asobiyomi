#include "popups.hpp"

#include <algorithm>
#include <borealis.hpp>
#ifdef __SWITCH__
#include <switch.h>
#endif

#include "../core.hpp"
#include "../incognito.hpp"
#include "../screens/screen.hpp"
#include "../script.hpp"
#include "ui/TextFit.hpp"

using namespace brls::literals;

namespace popups
{

static std::vector<std::string> offered;

const std::vector<std::string>& entries()
{
    return offered;
}

void choose(const std::string& title, const std::vector<std::string>& values, int selected, std::function<void(int)> chosen)
{
    core::log("menu: " + incognito::named(title));
    offered = values;
    // The action waits until the menu is gone: it may open a screen, and the focus must have come back first.
    auto* dropdown = new brls::Dropdown(
        title, values, [](int) {}, selected, [chosen](int which) {
            if (which >= 0)
                chosen(which);
        });
    brls::Application::pushActivity(new brls::Activity(dropdown));
}

void menu(const std::string& title, std::vector<Choice> choices, int selected)
{
    std::vector<std::string> labels;
    for (const Choice& choice : choices)
        labels.push_back(choice.label);
    choose(title, labels, selected, [choices](int which) { choices[which].run(); });
}

class RowsScreen : public brls::Activity
{
  public:
    RowsScreen(std::string title, std::vector<Row> rows)
        : title(std::move(title))
        , rows(std::move(rows))
    {
    }

    brls::View* createContentView() override
    {
        brls::Box* box;
        brls::ScrollingFrame* scroll = column(box);
        for (const Row& row : rows)
            if (row.run)
                box->addView(cell(row.label, row.value, [run = row.run] { brls::Application::popActivity(brls::TransitionAnimation::FADE, run); }));
            else
                box->addView(heading(row.label));
        auto* frame = new brls::AppletFrame(scroll);
        frame->setTitle(title);
        return frame;
    }

  private:
    std::string title;
    std::vector<Row> rows;
};

void menu(const std::string& title, std::vector<Row> rows)
{
    core::log("menu: " + incognito::named(title));
    brls::Application::pushActivity(new RowsScreen(title, std::move(rows)));
}

static brls::View* cellFor(const std::string& label, std::vector<bool>& on, size_t i)
{
    auto* cell = new brls::BooleanCell();
    cell->init(label, on[i], [&on, i](bool value) { on[i] = value; });
    return cell;
}

static brls::View* cellFor(const std::string& label, std::vector<int>& states, size_t i)
{
    auto* cell = new brls::DetailCell();
    cell->setText(label);
    const auto show = [cell, &states, i] {
        const int state = states[i];
        cell->setDetailText(state == 1 ? "filters/with"_i18n : state == 2 ? "filters/without"_i18n : "filters/any"_i18n);
        cell->setDetailTextColor(brls::Application::getTheme()[state ? "brls/list/listItem_value_color" : "asobi/faint"]);
    };
    show();
    cell->registerClickAction([&states, i, show](brls::View*) {
        states[i] = (states[i] + 1) % 3;
        show();
        return true;
    });
    return cell;
}

static brls::View* cellFor(const std::string& label, std::vector<Part>& parts, size_t i)
{
    auto* cell = new brls::DetailCell();
    cell->setText(label);
    const auto show = [cell, &parts, i] {
        const Part part = parts[i];
        cell->setDetailText(part == Part::All ? "hints/on"_i18n : part == Part::Some ? "categories/some"_i18n : "hints/off"_i18n);
        cell->setDetailTextColor(brls::Application::getTheme()[part == Part::None ? "asobi/faint" : "brls/list/listItem_value_color"]);
    };
    show();
    cell->registerClickAction([&parts, i, show, mixed = parts[i] == Part::Some](brls::View*) {
        const Part part = parts[i];
        parts[i]        = part == Part::Some ? Part::All : part == Part::All ? Part::None : mixed ? Part::Some : Part::All;
        show();
        return true;
    });
    return cell;
}

// A list of switches in a screen of its own. `Values`: what can be chosen for each, see `cellFor`. X, with the words `yes`, takes
// what was chosen, and B leaves everything as it was.
template <class Values>
class ManyScreen : public brls::Activity
{
  public:
    ManyScreen(std::string title, std::vector<std::string> values, Values on, std::function<void(Values)> chosen, std::string yes)
        : title(std::move(title))
        , values(std::move(values))
        , on(std::move(on))
        , chosen(std::move(chosen))
        , yes(std::move(yes))
    {
    }

    brls::View* createContentView() override
    {
        auto* box = new brls::Box(brls::Axis::COLUMN);
        box->setPadding(20, 60, 30, 60);
        for (size_t i = 0; i < values.size(); i++)
            box->addView(cellFor(values[i], on, i));
        auto* scroll = new brls::ScrollingFrame();
        scroll->setScrollingBehavior(brls::ScrollingBehavior::CENTERED);
        scroll->setContentView(box);
        scroll->setGrow(1);
        auto* frame = new brls::AppletFrame(scroll);
        frame->setTitle(title);
        return frame;
    }

    void onContentAvailable() override
    {
        const auto take = [this](brls::View*) {
            const auto done = [chosen = chosen, on = on] { chosen(on); };
            brls::Application::popActivity(brls::TransitionAnimation::FADE, done);
            return true;
        };
        registerAction(yes, brls::BUTTON_X, take);
        registerAction("hints/cancel"_i18n, brls::BUTTON_B, [](brls::View*) {
            brls::Application::popActivity();
            return true;
        });
    }

  private:
    std::string title;
    std::vector<std::string> values;
    Values on;
    std::function<void(Values)> chosen;
    std::string yes;
};

void chooseMany(const std::string& title, const std::vector<std::string>& values, std::vector<bool> on,
    std::function<void(std::vector<bool>)> chosen)
{
    core::log("choices: " + incognito::named(title));
    brls::Application::pushActivity(new ManyScreen<std::vector<bool>>(title, values, std::move(on), std::move(chosen), "hints/apply"_i18n));
}

void chooseStates(const std::string& title, const std::vector<std::string>& values, std::vector<int> states,
    std::function<void(std::vector<int>)> chosen)
{
    core::log("choices: " + incognito::named(title));
    brls::Application::pushActivity(new ManyScreen<std::vector<int>>(title, values, std::move(states), std::move(chosen), "hints/apply"_i18n));
}

void chooseParts(const std::string& title, const std::vector<std::string>& values, std::vector<Part> parts, const std::string& yes,
    std::function<void(std::vector<Part>)> chosen)
{
    core::log("choices: " + incognito::named(title));
    brls::Application::pushActivity(new ManyScreen<std::vector<Part>>(title, values, std::move(parts), std::move(chosen), yes));
}

// borealis puts a text that is too high for the screen on one line, running out of the box. Here its letters get smaller until it fits.
static brls::Dialog* dialogWith(const std::string& text, size_t buttons)
{
    brls::Style style = brls::Application::getStyle();
    const float above = style["brls/dialog/paddingTopBottom"], beside = style["brls/dialog/paddingLeftRight"];
    // As borealis lays it out: the box is 720 wide, a row of buttons 74 high with its line, and a third button has its own row.
    const float width = 720 - 2 * beside, room = brls::Application::contentHeight - 2 * above - (buttons > 2 ? 148 : 74);
    constexpr float SMALLEST = 14;

    auto* label = new brls::Label();
    label->setHorizontalAlign(brls::HorizontalAlign::CENTER);
    label->setSingleLine(false);
    for (float size = style["brls/dialog/fontSize"];; size -= 2)
    {
        const int lines   = std::max(1, static_cast<int>(room / (size * label->getLineHeight())));
        const auto fitted = snx::ui::fitLines(text, width, label->getFont(), size, label->getLineHeight(), lines);
        if (fitted.cut && size > SMALLEST)
            continue;
        label->setFontSize(size);
        label->setText(fitted.cut ? fitted.text : text);
        break;
    }

    auto* box = new brls::Box();
    box->addView(label);
    box->setAlignItems(brls::AlignItems::CENTER);
    box->setJustifyContent(brls::JustifyContent::CENTER);
    box->setPadding(above, beside, above, beside);
    return new brls::Dialog(box);
}

void ask(const std::string& question, const std::string& yes, std::function<void()> run)
{
    ask(question, { { yes, std::move(run) } });
}

void ask(const std::string& question, std::vector<Choice> answers)
{
    core::log("question: " + incognito::named(question));
    auto* dialog = dialogWith(question, answers.size() + 1);
    dialog->addButton("hints/cancel"_i18n, [] {});
    for (Choice& answer : answers)
        dialog->addButton(answer.label, std::move(answer.run));
    dialog->open();
}

void inform(const std::string& text)
{
    core::log("told: " + incognito::named(text));
    auto* dialog = dialogWith(text, 1);
    dialog->addButton("hints/ok"_i18n, [] {});
    dialog->open();
}

void message(const std::string& text)
{
    core::log("message: " + incognito::named(text));
    brls::Application::notify(text);
}

void keyboard(const std::string& title, const std::string& text, std::function<void(std::string)> done, const std::string& hint)
{
    // Its own keyboard writes at most 255 bytes.
    constexpr int LENGTH = 250;
    // Later, so that whatever opened it is finished.
    const auto answer = [done](std::string typed) { brls::sync([done, typed] { done(typed); }); };
    if (const auto typed = script::typed())
        return answer(*typed);
    brls::Application::getImeManager()->openForText(answer, title, hint, LENGTH, text);
}

void notes(const std::string& title, const std::string& text, std::function<void(std::string)> done)
{
    const size_t letters = static_cast<size_t>(std::count_if(text.begin(), text.end(), [](char c) { return (c & 0xC0) != 0x80; }));
    if (letters > LONGEST_NOTES)
        return message("manga/notes_too_long"_i18n);
    const int most    = static_cast<int>(std::max(NOTES, letters));
    const auto answer = [done](std::string typed) { brls::sync([done, typed] { done(typed); }); };
    if (const auto typed = script::typed())
        return answer(*typed);
#ifdef __SWITCH__
    // borealis's has no key for a new line, and takes 255 bytes.
    SwkbdConfig config;
    if (R_FAILED(swkbdCreate(&config, 0)))
        return;
    swkbdConfigMakePresetDefault(&config);
    swkbdConfigSetType(&config, SwkbdType_All);
    swkbdConfigSetHeaderText(&config, title.c_str());
    swkbdConfigSetStringLenMax(&config, most);
    swkbdConfigSetReturnButtonFlag(&config, 1);
    swkbdConfigSetInitialText(&config, text.c_str());
    swkbdConfigSetBlurBackground(&config, true);
    std::vector<char> typed(LONGEST_NOTES * 4 + 1);
    const bool taken = R_SUCCEEDED(swkbdShow(&config, typed.data(), typed.size()));
    swkbdClose(&config);
    if (taken)
        answer(typed.data());
#else
    brls::Application::getImeManager()->openForText(answer, title, "", most, text);
#endif
}

void password(const std::string& title, std::function<void(std::string)> done)
{
#ifdef __SWITCH__
    // borealis has no keyboard for one. The preset hides what is typed, and keeps it out of the suggestions.
    if (const auto text = script::typed())
        return brls::sync([done, text = *text] { done(text); });
    SwkbdConfig config;
    if (R_FAILED(swkbdCreate(&config, 0)))
        return keyboard(title, "", done);
    swkbdConfigMakePresetPassword(&config);
    swkbdConfigSetHeaderText(&config, title.c_str());
    swkbdConfigSetStringLenMax(&config, 100);
    swkbdConfigSetBlurBackground(&config, true);
    // A letter takes up to 3 bytes.
    char typed[0x200] = {};
    const bool taken  = R_SUCCEEDED(swkbdShow(&config, typed, sizeof(typed)));
    swkbdClose(&config);
    if (taken)
        brls::sync([done, text = std::string(typed)] { done(text); });
#else
    keyboard(title, "", done);
#endif
}

} // namespace popups
