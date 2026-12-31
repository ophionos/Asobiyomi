// A cover or an icon: an empty box until it is loaded. It stops loading when it goes.
#pragma once

#include <borealis.hpp>
#include <string>

#include "../images.hpp"

class Picture : public brls::Box
{
  public:
    Picture(float width, float height);
    ~Picture() override;
    // A name from images.hpp. Empty: nothing.
    void show(const std::string& name);
    // With another size it is empty afterwards, because pictures are loaded for one size.
    void resize(float width, float height);
    // Once a frame: draws one of the pictures that are ready.
    static void poll();

  private:
    void put(const snx::image::ImagePtr& decoded);

    float width, height;
    std::string name;
    brls::Image* image;
    snx::net::CancelToken cancel;
    snx::image::TextureLease lease;
};
