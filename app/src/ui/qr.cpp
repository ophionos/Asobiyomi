#include "qr.hpp"

#include <algorithm>
#include <cmath>

QrView::QrView(float size)
    : size(size)
{
    setDimensions(size, size);
    setShrink(0);
}

void QrView::show(std::vector<std::string> rows)
{
    this->rows = std::move(rows);
    setVisibility(this->rows.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
}

void QrView::draw(NVGcontext* vg, float x, float y, float, float, brls::Style, brls::FrameContext*)
{
    if (rows.empty())
        return;
    // Dark squares on white, in any theme: that is what a camera looks for. The border of four squares belongs to the code.
    const float square = std::floor(size / (rows.size() + 8)), edge = std::floor((size - square * rows.size()) / 2);
    nvgBeginPath(vg);
    nvgRoundedRect(vg, x, y, size, size, 8);
    nvgFillColor(vg, nvgRGB(255, 255, 255));
    nvgFill(vg);
    // Smooth edges would leave light lines between the squares.
    nvgShapeAntiAlias(vg, 0);
    nvgBeginPath(vg);
    for (size_t row = 0; row < rows.size(); row++)
        for (size_t from = rows[row].find('1'); from != std::string::npos;)
        {
            const size_t end = std::min(rows[row].find('0', from), rows[row].size());
            nvgRect(vg, x + edge + from * square, y + edge + row * square, (end - from) * square, square);
            from = rows[row].find('1', end);
        }
    nvgFillColor(vg, nvgRGB(0, 0, 0));
    nvgFill(vg);
    nvgShapeAntiAlias(vg, 1);
}
