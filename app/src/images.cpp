#include "images.hpp"

#include <borealis.hpp>
#include <chrono>
#include <fstream>
#include <iterator>
#include <map>
#ifdef __SWITCH__
#include <switch.h>
#endif

#include "core.hpp"

namespace images
{

namespace image = snx::image;

// The names above, as requests to the core.
static core::Json request(const std::string& name, bool fresh)
{
    const size_t slash     = name.find('/');
    const std::string kind = name.substr(0, slash);
    const std::string rest = name.substr(slash + 1);
    core::Json json      = { { "request", "image" }, { "kind", kind }, { "fresh", fresh } };
    if (kind == "cover")
        json["manga"] = std::stoll(rest);
    else if (kind == "icon")
        json["package"] = rest;
    else if (kind == "listed")
        json["address"] = rest;
    else
    {
        json["chapter"] = std::stoll(rest);
        json["index"]   = std::stoi(rest.substr(rest.find('/') + 1));
    }
    return json;
}

class FromCore : public image::Fetcher
{
  public:
    uint64_t fetch(const std::string& url, bool fresh, std::function<void(Answer)> done) override
    {
        const uint64_t id = requests.send(request(url, fresh), [done](const core::Json& event) {
            if (event.value("event", "") == "image")
                done({ std::move(core::data()), "", "" });
            else
                done({ "", event.value("error", "source"), event.value("detail", "") });
        });
        // The loader expects its answer later, not from in here.
        if (id == 0)
            brls::sync([done] { done({ "", "no_library", "" }); });
        return id;
    }
    void cancel(uint64_t id) override { requests.cancel(id); }

  private:
    core::Requests requests;
};

struct Images
{
    snx::core::RuntimeProfile profile;
    FromCore fetcher;
    image::TextureBudget textures { profile.textureBudgetBytes };
    image::ImageLoader loader { fetcher, profile };

    explicit Images(const snx::core::RuntimeProfile& profile)
        : profile(profile)
    {
        loader.onProblem = [](const std::string& problem) { core::log("not decoded: " + problem); };
    }
};
static std::unique_ptr<Images> all;

void start()
{
    uint64_t memory = 0;
#ifdef __SWITCH__
    svcGetInfo(&memory, InfoType_TotalMemorySize, CUR_PROCESS_HANDLE, 0);
#endif
    all = std::make_unique<Images>(snx::core::profileFor(memory));
}

void stop()
{
    all.reset();
}

void poll()
{
    all->loader.poll();
}

image::ImageLoader& loader()
{
    return all->loader;
}

image::TextureBudget& textures()
{
    return all->textures;
}

const snx::core::RuntimeProfile& profile()
{
    return all->profile;
}

static std::map<int64_t, int> changes;

std::string cover(int64_t manga)
{
    const auto changed = changes.find(manga);
    return "cover/" + std::to_string(manga) + (changed == changes.end() ? "" : "/" + std::to_string(changed->second));
}

void coverChanged(int64_t manga)
{
    changes[manga]++;
}

std::string page(int64_t chapter, int index)
{
    return "page/" + std::to_string(chapter) + "/" + std::to_string(index);
}

std::string icon(const std::string& package)
{
    return "icon/" + package;
}

std::string listed(const std::string& address)
{
    return "listed/" + address;
}

static std::string timeDecoding(const std::string& path, const std::string& name)
{
    std::ifstream file(path, std::ios::binary);
    const std::string bytes { std::istreambuf_iterator<char>(file), {} };
    const auto milliseconds = [&](snx::core::ImageSize box) {
        const auto start = std::chrono::steady_clock::now();
        for (int i = 0; i < 5; i++)
            if (!image::decodeImage(bytes, box, image::decodeLimitsFrom(profile()), snx::net::CancelToken()).ok())
                return -1.0;
        return std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - start).count() / 5;
    };
    const double whole = milliseconds({ 0, 0 });
    const double small = milliseconds({ 0, 720 });
    if (whole < 0 || small < 0)
        return "FAILED the " + name + " test page could not be decoded";
    return fmt::format("ok    decoding {} of 1000 x 1500: {:.1f} ms whole, {:.1f} ms for a screen of 720 lines", name, whole, small);
}

std::vector<std::string> timeDecoding()
{
    return { timeDecoding(BRLS_ASSET("test-page.jpg"), "JPEG"), timeDecoding(BRLS_ASSET("test-page.avif"), "AVIF"),
        timeDecoding(BRLS_ASSET("test-page.jxl"), "JPEG XL") };
}

} // namespace images
