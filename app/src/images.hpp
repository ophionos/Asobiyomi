// Pictures for the screens: covers, pages and icons, fetched by the core and decoded beside the interface.
#pragma once

#include <memory>
#include <string>
#include <vector>

#include "image/ImageLoader.hpp"

namespace images
{

void start();
void stop();
// Once a frame.
void poll();

snx::image::ImageLoader& loader();
snx::image::TextureBudget& textures();
const snx::core::RuntimeProfile& profile();

// Names for LoadRequest::url.
std::string cover(int64_t manga);
// It has another one now: it gets another name, so that nobody shows the old one from memory.
void coverChanged(int64_t manga);
std::string page(int64_t chapter, int index);
std::string icon(const std::string& package);
// A cover that a tracking service showed, by its address.
std::string listed(const std::string& address);

// How long a page of 1000 x 1500 takes, as a line for the log.
std::vector<std::string> timeDecoding();

} // namespace images
