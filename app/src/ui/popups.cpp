#include "popups.hpp"

#include <borealis.hpp>

#include "../core.hpp"
#include "../script.hpp"

using namespace brls::literals;

namespace popups
{

void choose(const std::string& title, const std::vector<std::string>& values, int selected, std::function<void(int)> chosen)
{
    core::log("menu: " + title);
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

// A list of switches in a screen of its own.
class ManyScreen : public brls::Activity
{
  public:
    ManyScreen(std::string title, std::vector<std::string> values, std::vector<bool> on, std::function<void(std::vector<bool>)> chosen)
        : title(std::move(title))
        , values(std::move(values))
        , on(std::move(on))
        , chosen(std::move(chosen))
    {
    }

    brls::View* createContentView() override
    {
        auto* box = new brls::Box(brls::Axis::COLUMN);
        box->setPadding(20, 60, 30, 60);
        for (size_t i = 0; i < values.size(); i++)
        {
            auto* cell = new brls::BooleanCell();
            cell->init(values[i], on[i], [this, i](bool value) { on[i] = value; });
            box->addView(cell);
        }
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
        registerAction("hints/back"_i18n, brls::BUTTON_B, [this](brls::View*) {
            const auto done = [chosen = chosen, on = on] { chosen(on); };
            brls::Application::popActivity(brls::TransitionAnimation::FADE, done);
            return true;
        });
    }

  private:
    std::string title;
    std::vector<std::string> values;
    std::vector<bool> on;
    std::function<void(std::vector<bool>)> chosen;
};

void chooseMany(const std::string& title, const std::vector<std::string>& values, std::vector<bool> on,
    std::function<void(std::vector<bool>)> chosen)
{
    core::log("choices: " + title);
    brls::Application::pushActivity(new ManyScreen(title, values, std::move(on), std::move(chosen)));
}

void ask(const std::string& question, const std::string& yes, std::function<void()> run)
{
    core::log("question: " + question);
    auto* dialog = new brls::Dialog(question);
    dialog->addButton("hints/cancel"_i18n, [] {});
    dialog->addButton(yes, run);
    dialog->open();
}

void inform(const std::string& text)
{
    core::log("told: " + text);
    auto* dialog = new brls::Dialog(text);
    dialog->addButton("hints/ok"_i18n, [] {});
    dialog->open();
}

void message(const std::string& text)
{
    core::log("message: " + text);
    brls::Application::notify(text);
}

void keyboard(const std::string& title, const std::string& text, std::function<void(std::string)> done)
{
    // Its own keyboard writes at most 255 bytes.
    constexpr int LENGTH = 250;
    // Later, so that whatever opened it is finished.
    const auto answer = [done](std::string typed) { brls::sync([done, typed] { done(typed); }); };
    if (const auto typed = script::typed())
        return answer(*typed);
    brls::Application::getImeManager()->openForText(answer, title, "", LENGTH, text);
}

} // namespace popups
