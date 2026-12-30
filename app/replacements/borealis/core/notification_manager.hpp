// Stands in for borealis's file of this name, which is under the GPL and so is deleted after the download (D20). It has just
// what borealis's Application calls: an empty box. W208 brings the app's own messages.
#pragma once

#include <borealis/core/box.hpp>
#include <borealis/core/logger.hpp>

namespace brls
{

class NotificationManager : public Box
{
  public:
    void notify(const std::string& text) { Logger::warning("a message that nobody shows: {}", text); }
};

} // namespace brls
