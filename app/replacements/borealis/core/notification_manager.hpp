// The app's short messages. Written for Asobiyomi, in place of borealis's file of this name, which is under the GPL and so is
// deleted after the download (D20). borealis's Application makes one, calls frame() last in every frame, and calls notify().
// The rest is in app/src/ui/notifications.cpp.
#pragma once

#include <borealis/core/box.hpp>
#include <borealis/core/time.hpp>
#include <deque>
#include <string>

namespace brls
{

class NotificationManager : public Box
{
  public:
    NotificationManager() { this->setFocusable(false); }

    void notify(const std::string& text)
    {
        // The same message again shows once.
        if (this->waiting.empty() || this->waiting.back() != text)
            this->waiting.push_back(text);
    }

    // One message at a time, in a rounded box above the bottom bar.
    void frame(FrameContext* ctx) override;

  private:
    std::deque<std::string> waiting;
    Time since = 0;
};

} // namespace brls
