#pragma once

#include <set>

#include "screen.hpp"

class ExtensionsTab : public Tab
{
  public:
    ExtensionsTab();
    ~ExtensionsTab() override;
    void refresh() override;

  private:
    void load(bool ask);
    void show(const Json& event);
    void rebuild(bool stay);
    void select(size_t index);
    void install(const Json& extension);
    void updateAll();
    void remove();
    void search();
    void menu();

    Json all = Json::array();
    std::vector<int> shown; // for each item of the list, its place in `all`; -1 for a heading
    std::string query;
    List* list;
    Switcher* place;
};

// Asks first. Those of one extension, or all without `package`.
void deleteCookies(const std::string& question, const Json& package = nullptr);
