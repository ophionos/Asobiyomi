// How nanovg asks for text whose letters join, move or run from the right (app/text/Shaping.cpp). C, because nanovg is.
#pragma once

#ifdef __cplusplus
extern "C" {
#endif

struct ShapedPiece
{
    int font; // nanovg's number of the font that `code` is a shape of. -1: `code` is a letter, drawn like any other
    unsigned int code;
    unsigned int letter;
    float x, y, advance; // for a shape, in parts of the font size. y goes up
    unsigned int start, next; // bytes from the start of the text
};

struct TextShaper
{
    // The pieces of a text, or 0 for one that needs none of this. In the order they are drawn, from the left, or one for each letter in the
    // order they are read, to measure and break lines: the first letter of a shape has its whole width. `fromRight` is the direction of
    // the paragraph, -1 if the text decides. The pieces stay where they are until the next call.
    int (*shape)(const char* text, const char* end, int drawn, int fromRight, const struct ShapedPiece** pieces);
    // Does the paragraph that starts here run from the right?
    int (*runsFromRight)(const char* text, const char* end);
};

// Lives in nanovg.c. Empty until letters.cpp fills it.
extern struct TextShaper textShaper;

#ifdef __cplusplus
}
#endif
