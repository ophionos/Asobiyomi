// The slider for the page in the reader's menu. It only draws: the reader moves it, with buttons and fingers.
#pragma once

#include <borealis.hpp>

#include "core/ReaderMath.hpp"

class PageSlider : public brls::View
{
  public:
    void show(int page, int count, snx::core::ReadingDirection direction);
    // The page at `x`, counted from this view's left edge.
    int pageAt(float x);

    void draw(NVGcontext* vg, float x, float y, float width, float height, brls::Style style, brls::FrameContext* ctx) override;

  private:
    int page = 0, count = 0;
    snx::core::ReadingDirection direction = snx::core::ReadingDirection::LeftToRight;
};
