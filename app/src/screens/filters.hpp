#pragma once

#include "screen.hpp"

// A source's search filters. `done` gets the same list with changed states.
class FilterScreen : public Screen
{
  public:
    FilterScreen(const Json& filters, std::function<void(const Json&)> done);
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    void add(brls::Box* box, const Json::json_pointer& at);

    Json filters;
    std::function<void(const Json&)> done;
};
