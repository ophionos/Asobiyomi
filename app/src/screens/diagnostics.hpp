// For the developers: benchmarks whose results can be sent to them, and the core's own tests, with their log lines.
#pragma once

#include <borealis.hpp>
#include <memory>
#include <string>
#include <vector>

#include "../benchmark.hpp"
#include "../core.hpp"

class DiagnosticsScreen : public brls::Activity
{
  public:
    // `autorun` (docs/TESTING.md): "tests" runs the offline tests and the benchmarks one after the other and closes the app, "writes"
    // changes a database without end. Empty: the user chooses.
    explicit DiagnosticsScreen(const std::string& autorun = "");
    ~DiagnosticsScreen() override;
    CONTENT_FROM_XML_RES("activity/diagnostics.xml");
    void onContentAvailable() override;

  private:
    void run(const std::string& test, std::function<void()> then = nullptr);
    void measure(std::function<void()> then = nullptr);
    void draw(std::function<void()> then);
    void report(std::function<void()> then);
    void start();
    void offer();
    void end(bool good);
    void add(const std::string& line);
    void show(size_t page);

    std::string autorun;
    bool running = false, good = true;
    std::vector<std::string> all;
    std::vector<std::vector<std::string>> codes;
    std::string file;
    size_t page = 0;
    std::shared_ptr<bool> alive = std::make_shared<bool>(true);
    std::unique_ptr<benchmark::Decoding> decoding;
    core::Requests requests;
    BRLS_BIND(brls::Label, status, "status");
    BRLS_BIND(brls::Box, lines, "lines");
};
