#pragma once

#include "screen.hpp"

// The tracking services: who is logged in.
class AccountsScreen : public Screen
{
  public:
    AccountsScreen();
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    void load();

    Json trackers   = Json::array();
    List* list      = nullptr;
    Switcher* place = nullptr;
};

// Shows the address of a page for the user's phone, and waits until they have logged in there.
class LoginScreen : public Screen
{
  public:
    explicit LoginScreen(const Json& tracker);
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    void ask();

    Json tracker;
    std::string name;
    Switcher* place       = nullptr;
    brls::Label* address  = nullptr;
    brls::Label* progress = nullptr;
};

// For a service that wants a name and a password. They are typed here, because others in the Wi-Fi could read what a phone sends.
class PasswordScreen : public Screen
{
  public:
    explicit PasswordScreen(const Json& tracker);
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    void show();
    void choose(size_t index);
    void logIn();

    Json service;
    std::string name;
    std::string user;
    std::string password;
    List* list      = nullptr;
    Switcher* place = nullptr;
};

// One manga at each service: link it, change what the list says, unlink it.
class TrackingScreen : public Screen
{
  public:
    TrackingScreen(int64_t manga, const std::string& title);
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    void load(bool refresh);
    void show();
    void choose(size_t index);
    void set(const Json& service, const char* what, const Json& value);
    void send(Json request);
    void find(const Json& service);

    core::News news;
    int64_t manga;
    std::string name;
    Json trackers   = Json::array();
    Json tracks     = Json::array();
    List* list      = nullptr;
    Switcher* place = nullptr;
};

// What a service knows by a title. A links it.
class TrackFindScreen : public Screen
{
  public:
    TrackFindScreen(int64_t manga, const Json& service, const std::string& query);
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    void load();
    void change();

    int64_t manga;
    Json service;
    std::string query;
    Json found      = Json::array();
    List* list      = nullptr;
    Switcher* place = nullptr;
};
