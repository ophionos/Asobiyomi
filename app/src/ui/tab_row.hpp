// The categories in a row above the library. L and R go from one to the next, a finger opens the one it touches. When there are more
// than fit, those around the open one are shown.
#pragma once

#include <borealis.hpp>
#include <functional>
#include <string>
#include <vector>

class TabRow : public brls::Box
{
  public:
    TabRow();
    // Hidden when there are none.
    void show(std::vector<std::string> names, size_t open);
    // While they can't be changed.
    void rest(bool on);
    void onLayout() override;

    std::function<void(size_t)> onSelect;
    // To the one before or after.
    std::function<void(int)> onStep;

  private:
    class Tab;
    void arrange();

    std::vector<std::string> names;
    size_t open = 0, from = 0; // `from`: the first one that is shown
    float arranged = 0;
    bool resting = false;
    brls::Label *left, *right;
    brls::Box* inside;
    std::vector<Tab*> tabs;
    std::shared_ptr<bool> alive = std::make_shared<bool>(true);
};
