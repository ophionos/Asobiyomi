#pragma once

#include "screen.hpp"

// Adding, naming, ordering and deleting the library's categories.
class CategoriesScreen : public Screen
{
  public:
    CategoriesScreen();
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    // `at`: the row that gets the focus.
    void load(std::optional<size_t> at = std::nullopt);
    // A new one, or another name for one that is there.
    void name(const std::string& before, const Json& category = nullptr);
    void menu(size_t index);
    void move(size_t from, size_t to);

    Json categories = Json::array();
    List* list      = nullptr;
    Switcher* place = nullptr;
};
