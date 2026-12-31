// Hidden: runs the core's own tests and shows their log lines.
#pragma once

#include <borealis.hpp>
#include <deque>

#include "../core.hpp"

class DiagnosticsScreen : public brls::Activity
{
  public:
    // `autorun` (docs/TESTING.md): "tests" runs the offline tests one after the other and closes the app, "writes" changes a
    // database without end. Empty: the user chooses.
    explicit DiagnosticsScreen(const std::string& autorun = "");
    CONTENT_FROM_XML_RES("activity/diagnostics.xml");
    void onContentAvailable() override;

  private:
    void run(const std::string& test, std::function<void()> then = nullptr);
    void decode();
    void show(const std::string& line);

    std::string autorun;
    bool running = false;
    std::deque<std::string> shown;
    core::Requests requests;
    BRLS_BIND(brls::Label, status, "status");
    BRLS_BIND(brls::Label, lines, "lines");
};
