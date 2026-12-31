// The app's short messages. Written for Asobiyomi, in place of borealis's file of this name, which is under the GPL and so is
// deleted after the download (D20). borealis's Application makes one, calls frame() last in every frame, and calls notify().
// The rest is in app/src/ui/notifications.cpp.
#pragma once

#include <algorithm>
#include <borealis/core/box.hpp>
#include <borealis/core/time.hpp>
#include <deque>
#include <string>

namespace brls
{

class NotificationManager : public Box
{
  public:
    NotificationManager()
    {
        the = this;
        this->setFocusable(false);
    }

    void notify(const std::string& text)
    {
        // The same message again shows once.
        if (this->waiting.empty() || this->waiting.back() != text)
            this->waiting.push_back(text);
    }

    // One message at a time, in a rounded box above the bottom bar.
    void frame(FrameContext* ctx) override;

    // What it said is no longer so.
    static void withdraw(const std::string& text)
    {
        auto& waiting = the->waiting;
        if (!waiting.empty() && waiting.front() == text)
            the->since = 0;
        waiting.erase(std::remove(waiting.begin(), waiting.end(), text), waiting.end());
    }

  private:
    inline static NotificationManager* the = nullptr;
    std::deque<std::string> waiting;
    Time since = 0;
};

} // namespace brls
