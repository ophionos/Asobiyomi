#pragma once

#include <nanovg.h>

// Ours: how the reader changes colors without touching the pictures. Each is one rectangle that the graphics chip mixes with what is
// there, so it costs next to nothing, also where pages move.
namespace snx::ui {

// Turns the colors inside around. `alpha`: how much of it, while the screen fades.
inline void invertColors(NVGcontext* vg, float x, float y, float width, float height, float alpha) {
    nvgSave(vg);
    nvgGlobalCompositeBlendFuncSeparate(vg, NVG_ONE_MINUS_DST_COLOR, NVG_ONE_MINUS_SRC_COLOR, NVG_ONE, NVG_ONE_MINUS_SRC_ALPHA);
    nvgBeginPath(vg);
    nvgRect(vg, x, y, width, height);
    nvgFillColor(vg, nvgRGBAf(1, 1, 1, alpha));
    nvgFill(vg);
    nvgRestore(vg);
}

// As if seen through colored glass: white becomes `color`, and black stays black.
inline void tintColors(NVGcontext* vg, float x, float y, float width, float height, NVGcolor color) {
    nvgSave(vg);
    nvgGlobalCompositeBlendFuncSeparate(vg, NVG_ZERO, NVG_SRC_COLOR, NVG_ZERO, NVG_ONE);
    nvgBeginPath(vg);
    nvgRect(vg, x, y, width, height);
    nvgFillColor(vg, color);
    nvgFill(vg);
    nvgRestore(vg);
}

}  // namespace snx::ui
