#pragma once

#include "../ui/picture.hpp"
#include "screen.hpp"

// A manga's cover, as large as fits. It can be saved, and another picture can take its place.
class CoverScreen : public Screen
{
  public:
    // `own`: the user chose it.
    CoverScreen(int64_t manga, const std::string& title, bool own);
    brls::View* content() override;
    void onContentAvailable() override;

    // Sends a request that saves a picture, `save_cover` or `save_page`, and says where it is.
    static void save(const Json& request);

  private:
    void chooseFile();
    void set(Json request, bool own);
    void show();

    int64_t manga;
    bool own;
    Picture* picture = nullptr;
};
