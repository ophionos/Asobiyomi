#include "qr.hpp"

#include <algorithm>
#include <cmath>

QrView::QrView(float size)
    : size(size)
{
    setDimensions(size, size);
    setShrink(0);
}

QrView::~QrView()
{
    show({});
}

void QrView::show(std::vector<std::string> rows)
{
    NVGcontext* vg = brls::Application::getNVGContext();
    const int old  = picture;
    picture        = 0;
    squares        = static_cast<int>(rows.size());
    if (squares > 0)
    {
        // As a picture, because each square drawn by itself is a command for the graphics chip: a large code has thousands, and the app
        // closes when a frame has more of them than deko3d has room for.
        std::vector<uint8_t> pixels(static_cast<size_t>(squares) * squares * 4, 255);
        for (int row = 0; row < squares; row++)
            for (int column = 0; column < std::min(squares, static_cast<int>(rows[row].size())); column++)
                if (rows[row][column] == '1')
                    std::fill_n(&pixels[(static_cast<size_t>(row) * squares + column) * 4], 3, 0);
        picture = nvgCreateImageRGBA(vg, squares, squares, NVG_IMAGE_NEAREST, pixels.data());
    }
    if (old != 0)
        nvgDeleteImage(vg, old);
    setVisibility(picture == 0 ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
}

void QrView::draw(NVGcontext* vg, float x, float y, float, float, brls::Style, brls::FrameContext*)
{
    if (picture == 0)
        return;
    // Dark squares on white, in any theme: that is what a camera looks for. The border of four squares belongs to the code.
    const float whole = std::floor(size / (squares + 8)) * squares, edge = std::floor((size - whole) / 2);
    nvgBeginPath(vg);
    nvgRoundedRect(vg, x, y, size, size, 8);
    nvgFillColor(vg, nvgRGB(255, 255, 255));
    nvgFill(vg);
    nvgBeginPath(vg);
    nvgRect(vg, x + edge, y + edge, whole, whole);
    nvgFillPaint(vg, nvgImagePattern(vg, x + edge, y + edge, whole, whole, 0, picture, 1));
    nvgFill(vg);
}
