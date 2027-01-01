#include "update_line.hpp"

#include "popups.hpp"
#include "words.hpp"

using namespace brls::literals;

UpdateLine::UpdateLine()
    : news("update", [this](const core::Json& event) { show(event); })
{
    setAxis(brls::Axis::COLUMN);
    setPadding(14, 24, 4, 44);
    addView(text = new brls::Label());
    text->setFontSize(18);
    text->setTextColor(brls::Application::getTheme()["asobi/faint"]);
    setVisibility(brls::Visibility::GONE);
    requests.send({ { "request", "update" } }, [this](const core::Json& event) { show(event); });
}

void UpdateLine::show(const core::Json& event)
{
    const bool running = event.value("running", false);
    if (running)
        text->setText(brls::getStr("new/asking", event["done"].get<int>(), event["total"].get<int>()));
    setVisibility(running ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
}

void updateLibrary(core::Requests& requests, std::optional<int64_t> category)
{
    core::Json request = { { "request", "update_library" } };
    if (category)
        request["category"] = *category;
    requests.send(request, [](const core::Json& event) {
        if (event.value("event", "") == "error")
            popups::message(words::problem(event).title);
        else if (event.value("already", false))
            popups::ask("new/stop_question"_i18n, "new/stop"_i18n, [] { core::lasting().send({ { "request", "stop_update" } }, [](const core::Json&) {}); });
        else if (event["total"] == 0)
            popups::message(event["skipped"] == 0 ? "new/nothing_to_ask"_i18n : "new/all_skipped"_i18n);
    });
}
