// Hidden: runs the core's own tests and shows their log lines.
#pragma once

#include <borealis.hpp>
#include <deque>

#include "../core.hpp"

class DiagnosticsScreen : public brls::Activity
{
  public:
    // With `automatic` it runs the offline tests one after the other and closes the app.
    explicit DiagnosticsScreen(bool automatic);
    CONTENT_FROM_XML_RES("activity/diagnostics.xml");
    void onContentAvailable() override;

  private:
    void run(const std::string& test, std::function<void()> then = nullptr);

    bool automatic;
    bool running = false;
    std::deque<std::string> shown;
    core::Requests requests;
    BRLS_BIND(brls::Label, status, "status");
    BRLS_BIND(brls::Label, lines, "lines");
};
