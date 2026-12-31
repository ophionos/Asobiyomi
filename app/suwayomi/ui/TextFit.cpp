#include "ui/TextFit.hpp"

#include <borealis.hpp>

#include "Shaping.hpp"

namespace snx::ui {

void dropLast(std::string& text) {
    // In UTF-8 the bytes after a character's first are 10xxxxxx.
    while (!text.empty() && (static_cast<unsigned char>(text.back()) & 0xC0) == 0x80) {
        text.pop_back();
    }
    if (!text.empty()) {
        text.pop_back();
    }
}

// Asobiyomi: rewritten. The lines are broken here and not again when drawn, where a space could start a line, and a line that
// fits by a hair could break before its last word.
FittedText fitLines(const std::string& text, float width, int font, float fontSize, float lineHeight, int maxLines) {
    FittedText fitted{text, false};
    if (maxLines < 1 || text.empty()) {
        return fitted;
    }
    NVGcontext* vg = brls::Application::getNVGContext();
    nvgSave(vg);
    nvgFontFaceId(vg, font);
    nvgFontSize(vg, fontSize);
    nvgTextLineHeight(vg, lineHeight);
    // A little to spare: at another scale, as in the dock, the same line comes out slightly wider.
    width *= 0.97f;
    fitted.text.clear();
    const char* at = text.c_str();
    const char* const end = at + text.size();
    // Each line is a paragraph of its own from here on. If its first word runs the other way than the text's first, a sign says so.
    const char* paragraph = at;
    for (int line = 0; at < end; ++line) {
        while (*at == ' ') {
            ++at;
        }
        NVGtextRow row;
        if (at == end || nvgTextBreakLines(vg, at, end, width, &row, 1) == 0) {
            break;
        }
        if (line == maxLines) {
            fitted.cut = true;
            break;
        }
        const char* last = row.end;
        while (last > row.start && last[-1] == ' ') {
            --last;
        }
        const bool fromRight = text::runsFromRight(paragraph, end);
        const char* sign = fromRight == text::runsFromRight(row.start, last) ? "" : fromRight ? "\u200F" : "\u200E";
        fitted.text.append(line > 0 ? "\n" : "").append(sign).append(row.start, last);
        at = row.next;
        if (at > row.start && at[-1] == '\n') {
            paragraph = at;
        }
    }
    if (fitted.cut) {
        const std::string ellipsis = "…";
        const std::size_t start = fitted.text.rfind('\n') == std::string::npos ? 0 : fitted.text.rfind('\n') + 1;
        const auto fits = [&] { return nvgTextBounds(vg, 0, 0, (fitted.text.substr(start) + ellipsis).c_str(), nullptr, nullptr) <= width; };
        while (fitted.text.size() > start && !fits()) {
            dropLast(fitted.text);
        }
        fitted.text += ellipsis;
    }
    nvgRestore(vg);
    return fitted;
}

void setFitted(brls::Label* label, const std::string& text) {
    const bool right = text.find('\n') == std::string::npos && text::runsFromRight(text.data(), text.data() + text.size());
    label->setHorizontalAlign(right ? brls::HorizontalAlign::RIGHT : brls::HorizontalAlign::LEFT);
    label->setText(text);
}

float textWidth(const std::string& text, int font, float fontSize) {
    NVGcontext* vg = brls::Application::getNVGContext();
    nvgSave(vg);
    nvgFontFaceId(vg, font);
    nvgFontSize(vg, fontSize);
    const float width = nvgTextBounds(vg, 0, 0, text.c_str(), nullptr, nullptr);
    nvgRestore(vg);
    return width;
}

}  // namespace snx::ui
