// A QR code for a phone's camera. The core makes it (`code` in crates/asobi-core/src/web.rs).
#pragma once

#include <borealis.hpp>
#include <string>
#include <vector>

class QrView : public brls::Box
{
  public:
    explicit QrView(float size);
    ~QrView() override;
    // A text of 0 and 1 for each row. Nothing is shown, and no room taken, without any.
    void show(std::vector<std::string> rows);
    void draw(NVGcontext* vg, float x, float y, float width, float height, brls::Style style, brls::FrameContext* ctx) override;

  private:
    float size;
    // The code as a picture with one pixel for each square. 0 is none.
    int picture = 0;
    int squares = 0;
};
