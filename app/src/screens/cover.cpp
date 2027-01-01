#include "cover.hpp"

#include "../images.hpp"

using namespace brls::literals;

CoverScreen::CoverScreen(int64_t manga, const std::string& title, bool own)
    : Screen(title)
    , manga(manga)
    , own(own)
{
}

brls::View* CoverScreen::content()
{
    auto* box = new brls::Box(brls::Axis::COLUMN);
    box->setAlignItems(brls::AlignItems::CENTER);
    box->setJustifyContent(brls::JustifyContent::CENTER);
    box->setGrow(1);
    // Between the title and the buttons.
    picture = new Picture(1160, 530, true);
    // borealis needs something that has the focus, or no button works.
    picture->setFocusable(true);
    picture->setHideHighlight(true);
    box->addView(picture);
    return box;
}

void CoverScreen::onContentAvailable()
{
    button("manga/cover_save"_i18n, brls::BUTTON_X, [this] { save({ { "request", "save_cover" }, { "manga", manga } }); });
    button("manga/cover_other"_i18n, brls::BUTTON_Y, [this] { chooseFile(); });
    show();
}

void CoverScreen::show()
{
    picture->show(images::cover(manga));
    core::log(own ? "screen cover: own" : "screen cover: of the source");
}

void CoverScreen::save(const Json& request)
{
    // It goes on when the screen is left.
    core::lasting().send(request, [](const Json& event) {
        failed(event) ? complain(event) : popups::message(brls::getStr("manga/picture_saved", event["file"].get<std::string>()));
    });
}

void CoverScreen::set(Json request, bool own)
{
    request["request"] = "set_cover";
    request["manga"]   = manga;
    requests.send(request, [this, own](const Json& event) {
        if (failed(event))
            return complain(event);
        images::coverChanged(manga);
        this->own = own;
        show();
    });
}

void CoverScreen::chooseFile()
{
    requests.send({ { "request", "pictures" }, { "manga", manga } }, [this](const Json& event) {
        if (failed(event))
            return complain(event);
        std::vector<popups::Choice> choices;
        if (own)
            choices.push_back({ "manga/cover_of_source"_i18n, [this] { set(Json::object(), false); } });
        for (const std::string file : event["files"])
            choices.push_back({ file.substr(file.rfind('/') + 1), [this, file] { set({ { "file", file } }, true); } });
        if (choices.empty())
            return popups::inform("manga/cover_none"_i18n);
        popups::menu("manga/cover_choose"_i18n, choices);
    });
}
