// Asobiyomi: which translation fits, and the forms of amounts (app/text).
#include <doctest/doctest.h>

#include "Languages.hpp"

TEST_CASE("the best translation for a language") {
    const std::vector<std::string> there = {"en-US", "es", "fr", "pt-BR", "zh-Hant"};
    CHECK(text::bestLanguage("fr", there) == "fr");
    CHECK(text::bestLanguage("fr-CA", there) == "fr");
    CHECK(text::bestLanguage("es-419", there) == "es");
    CHECK(text::bestLanguage("pt", there) == "pt-BR");
    CHECK(text::bestLanguage("zh-TW", there) == "zh-Hant");
    CHECK(text::bestLanguage("zh-Hans", there) == "en-US");
    CHECK(text::bestLanguage("en-GB", there) == "en-US");
    CHECK(text::bestLanguage("ja", there) == "en-US");
    CHECK(text::bestLanguage("", there) == "en-US");
}

TEST_CASE("the form of an amount") {
    const auto forms = [](const char* language, std::initializer_list<long long> counts) {
        std::string all;
        for (const long long count : counts) {
            all += (all.empty() ? "" : " ") + text::pluralForm(language, count);
        }
        return all;
    };
    CHECK(forms("en-US", {0, 1, 2, 21}) == "other one other other");
    CHECK(forms("fr", {0, 1, 2}) == "one one other");
    CHECK(forms("pt-BR", {0, 1, 2}) == "one one other");
    CHECK(forms("ja", {0, 1, 2}) == "other other other");
    CHECK(forms("ru", {1, 2, 5, 11, 12, 21, 22, 111}) == "one few many many many one few many");
    CHECK(forms("pl", {1, 2, 5, 12, 21, 22}) == "one few many many many few");
    CHECK(forms("cs", {0, 1, 2, 5, 22}) == "other one few other other");
    CHECK(forms("ro", {0, 1, 2, 19, 20, 101}) == "few one few few other few");
    CHECK(forms("ar", {0, 1, 2, 3, 11, 100, 102, 103}) == "zero one two few many other other few");
    CHECK(forms("he", {1, 2, 3}) == "one two other");
}
