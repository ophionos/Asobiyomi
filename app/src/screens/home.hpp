// The first screen. W208 replaces it with the real tabs.
#pragma once

#include <borealis.hpp>

#include "../core.hpp"

class HomeScreen : public brls::Activity
{
  public:
    // `ready` runs once, when the core has answered.
    HomeScreen(bool coreRuns, std::function<void()> ready);
    CONTENT_FROM_XML_RES("activity/home.xml");
    void onContentAvailable() override;

  private:
    bool coreRuns;
    std::function<void()> ready;
    core::Requests requests;
    BRLS_BIND(brls::Label, status, "status");
};
