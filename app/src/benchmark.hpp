// What the benchmarks measure with pictures and on the screen (docs/TESTING.md). The core does the rest (crates/asobi-core/src/benchmark.rs).
// Their lines are log lines, so they are English and not in the label files.
#pragma once

#include <borealis.hpp>
#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "image/DecodedImage.hpp"
#include "image/WorkerPool.hpp"
#include "net/CancelToken.hpp"

namespace benchmark
{

using Line = std::function<void(const std::string&)>;

// The time, and how the console runs.
std::vector<std::string> console();

// Decodes pages of all kinds on the threads that the reader uses for it. Stops when it goes.
class Decoding
{
  public:
    // Both are called on the interface's thread.
    Decoding(Line line, std::function<void()> done);
    ~Decoding();

  private:
    void measure();
    void say(const std::string& text);

    Line line;
    std::function<void()> done;
    std::shared_ptr<bool> alive = std::make_shared<bool>(true);
    snx::net::CancelToken stop;
    std::unique_ptr<snx::image::WorkerPool> first, both;
};

// Fills the screen for a few seconds, as the reader and the library do, and counts how long each frame takes.
class Drawing : public brls::Activity
{
  public:
    // `done` is called when it has closed itself. Not if the user leaves it.
    Drawing(Line line, std::function<void()> done, std::function<void()> left);
    brls::View* createContentView() override;

  private:
    Line line;
    std::function<void()> done, left;
};

} // namespace benchmark
