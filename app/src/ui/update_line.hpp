// "Asking for new chapters: 12 of 185", above a list while an update of the library runs.
#pragma once

#include <borealis.hpp>
#include <optional>

#include "../core.hpp"

class UpdateLine : public brls::Box
{
  public:
    UpdateLine();

  private:
    void show(const core::Json& event);

    brls::Label* text;
    core::News news;
    core::Requests requests;
};

// Starts one, or asks whether to stop the one that runs. `category`: only what is in there, 0 for what is in none.
void updateLibrary(core::Requests& requests, std::optional<int64_t> category = std::nullopt);
