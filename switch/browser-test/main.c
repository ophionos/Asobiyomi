// A test app for issue #29: can the console's hidden browser log in to a site for Asobiyomi?
//
// It is separate from Asobiyomi and uses nothing of it. It asks the table's questions, shows the answers, and writes them to
// RESULTS. The words here are for whoever tests, and only in English. Uses libnx, and server.c for the pages.
#include "server.h"

#include <arpa/inet.h>
#include <errno.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <switch.h>
#include <sys/socket.h>

#define RESULTS "sdmc:/switch/asobiyomi-browser-test.txt"

enum { OPENS, REACHES, TYPES, COOKIE, GOES_ON, PHONE, HIDDEN, QUESTIONS };
static const char *const questions[QUESTIONS] = {
    "Does the hidden browser open?",
    "Does it reach a page of this app?",
    "Can you type on the page?",
    "Is the login's cookie in the app?",
    "Does the app go on afterwards?",
    "Does a phone reach the page?",
    "Hidden: does a script send a result?",
};
static char results[QUESTIONS][64];
static char firmware[0x18] = "?";
static bool full;
// Where the browser finds the pages: 127.0.0.1, or the console's address in the Wi-Fi if it can't get there.
static bool over_wifi;
static char host[INET_ADDRSTRLEN];
static PadState pad;

static void write_down(const char *text) {
    FILE *f = fopen(RESULTS, "a");
    if (!f) return;
    fprintf(f, "%s\n", text);
    fclose(f);
}

static void say(const char *format, ...) {
    char text[512];
    va_list list;
    va_start(list, format);
    vsnprintf(text, sizeof text, format, list);
    va_end(list);
    printf("%s\n", text);
    consoleUpdate(NULL);
    write_down(text);
}

// An answer: into the table on the screen (menu), and as a row for the issue into the file.
static void result(int question, const char *format, ...) {
    va_list list;
    va_start(list, format);
    vsnprintf(results[question], sizeof results[question], format, list);
    va_end(list);
    char row[160];
    snprintf(row, sizeof row, "| %s | %s | %s |", questions[question], firmware, results[question]);
    write_down(row);
}

static bool start(in_addr_t address) {
    if (server_start(address)) return true;
    say("FAILED: no server: %s", strerror(errno));
    return false;
}

static bool wifi_address(void) {
    u32 ip = 0;
    Result rc = nifmGetCurrentIpAddress(&ip);
    if (R_SUCCEEDED(rc) && ip) return inet_ntop(AF_INET, &ip, host, sizeof host);
    say("The console isn't connected to a network (0x%x).", rc);
    return false;
}

static bool start_for_browser(void) {
    if (!over_wifi) {
        strcpy(host, "127.0.0.1");
        return start(INADDR_LOOPBACK);
    }
    say("Over the console's address in the Wi-Fi:");
    return wifi_address() && start(INADDR_ANY);
}

static bool page(WebCommonConfig *config, const char *name) {
    char url[128];
    server_address(url, sizeof url, host, name);
    Result rc = webPageCreate(config, url);
    if (R_SUCCEEDED(rc)) rc = webConfigSetWhitelist(config, ".*");
    if (R_FAILED(rc)) say("FAILED: the browser's settings: 0x%x", rc);
    return R_SUCCEEDED(rc);
}

// The browser needs the memory of a game, and may refuse while the console wants an update.
static bool possible(void) {
    if (!full) say("Not possible here: close this, hold R while starting a game, and open it from there.");
    return full;
}

// Closes the browser once it asks for the last page. libnx has a return address for that (webConfigSetCallbackUrl), but there is no
// room for it beside the start address and the whitelist: all settings together may have 8 KB.
static volatile bool browser_gone;
static Result closing;

static void close_when_finished(void *config) {
    while (!browser_gone && !server_seen().finished) svcSleepThread(100000000ULL);
    if (browser_gone) return;
    // A moment to show that page, in case the browser can't be closed.
    svcSleepThread(500000000ULL);
    if (!browser_gone) closing = webConfigRequestExit(config);
}

// Before the next step: the page may be within reach at the other address.
static void other_address(Seen seen) {
    if (!seen.requests && !over_wifi) say("The browser didn't get to the page. Press -, then A and X again.");
}

static void login(void) {
    static WebCommonConfig config;
    static WebCommonReply reply;
    if (!possible() || !start_for_browser()) return;
    if (page(&config, "form")) {
        say("The browser opens. Type the word it asks for, press Log in, then Back to the app.");
        memset(&reply, 0, sizeof reply);
        Thread closer;
        browser_gone = false;
        closing = 0;
        bool watched = R_SUCCEEDED(threadCreate(&closer, close_when_finished, &config, NULL, 0x4000, 0x2C, -2));
        if (watched && R_FAILED(threadStart(&closer))) {
            threadClose(&closer);
            watched = false;
        }
        if (!watched) say("It won't close by itself: press X there at the end.");
        Result rc = webConfigShow(&config, &reply);
        browser_gone = true;
        if (watched) {
            threadWaitForExit(&closer);
            threadClose(&closer);
        }
        Seen seen = server_seen();
        WebExitReason reason = 0;
        Result has_reason = webReplyGetExitReason(&reply, &reason);

        if (R_FAILED(rc)) result(OPENS, "error 0x%x%s", rc, seen.requests ? ", but it asked for pages" : "");
        else result(OPENS, seen.requests ? "yes" : "unclear: no error, and no request");
        result(REACHES, seen.form_shown ? "yes" : "no");
        result(TYPES, seen.typed ? "yes" : seen.logged_in ? "no: the word didn't arrive" : "unclear: no login arrived");
        result(COOKIE, seen.cookies_kept && seen.welcome_shown ? "yes, also HttpOnly"
            : seen.logged_in ? "in part: logged in, but no welcome" : "no: no login arrived");
        if (R_SUCCEEDED(has_reason))
            say("closed by: %s (%d)", reason == WebExitReason_Requested ? "this app" : "the user, or an error", reason);
        if (R_FAILED(closing)) say("closing it: 0x%x", closing);
        if (seen.cookie_leaked) say("FAILED: the browser had one of the cookies");
        if (seen.agent[0]) say("browser: %s", seen.agent);
        other_address(seen);
    }
    // Pages must still work after the browser has gone. A new start forgets the login.
    const char *wrong = start(INADDR_LOOPBACK) ? server_check() : "no server";
    result(GOES_ON, wrong ? "no: %s" : "yes", wrong);
    server_stop();
}

static void hidden(void) {
    static WebCommonConfig config;
    static WebCommonReply reply;
    static WebSession session;
    if (!possible() || !start_for_browser()) return;
    if (!page(&config, "hidden")) {
        server_stop();
        return;
    }
    Result rc = webConfigSetJsExtension(&config, true);
    if (R_SUCCEEDED(rc)) rc = webConfigSetBootMode(&config, WebSessionBootMode_AllForegroundInitiallyHidden);
    if (R_FAILED(rc)) {
        result(HIDDEN, "no: settings 0x%x", rc);
        server_stop();
        return;
    }
    say("Starting it out of sight. This takes up to 30 seconds. Watch: does the screen change?");
    webSessionCreate(&session, &config);
    rc = webSessionStart(&session, NULL);
    if (R_FAILED(rc)) {
        result(HIDDEN, "no: it doesn't start, 0x%x", rc);
        webSessionClose(&session);
        server_stop();
        return;
    }
    bool message = false, ended = false;
    Result receive = 0;
    // After the first of the two ways has worked, 5 more seconds for the other.
    for (int i = 0, last = 300; i < last && !ended && appletMainLoop(); i++) {
        char text[256];
        u64 size = 0;
        bool got = false;
        receive = webSessionTryReceiveContentMessage(&session, text, sizeof text, &size, &got);
        if (R_SUCCEEDED(receive) && got) {
            text[size < sizeof text ? size : sizeof text - 1] = 0;
            if (!strncmp(text, SCRIPT_RESULT, strlen(SCRIPT_RESULT))) message = true;
            else say("another message, of %lu bytes", size);
        }
        bool called = server_seen().script_called;
        if (message && called) break;
        if ((message || called) && last == 300) last = i + 50 < 300 ? i + 50 : 300;
        ended = appletHolderCheckFinished(&config.holder);
        svcSleepThread(100000000ULL);
    }
    Seen seen = server_seen();
    if (!ended) {
        // Asks it to close, and closes it by force after 15 seconds.
        Result close = appletHolderRequestExitOrTerminate(&config.holder, 15000000000ULL);
        if (R_FAILED(close)) say("it had to be closed by force: 0x%x", close);
    }
    rc = webSessionWaitForExit(&session, &reply);
    webSessionClose(&session);

    // Only the one in front of the screen knows. A press from before doesn't count.
    say("Did anything of the browser show on the screen?  A: no, nothing   X: yes");
    const char *screen = "not answered";
    padUpdate(&pad);
    while (appletMainLoop()) {
        padUpdate(&pad);
        u64 down = padGetButtonsDown(&pad);
        if (down & HidNpadButton_A) screen = "nothing showed";
        if (down & HidNpadButton_X) screen = "it showed";
        if (down & (HidNpadButton_A | HidNpadButton_X)) break;
        consoleUpdate(NULL);
    }
    say("on the screen: %s", screen);

    result(HIDDEN, message && seen.script_called ? "yes, by message and by request" : message ? "yes, by message only"
        : seen.script_called ? "yes, by request only" : seen.requests ? "no: the page loads, no result" : "no: the page isn't loaded");
    if (ended) say("it closed by itself");
    other_address(seen);
    if (R_FAILED(receive)) say("messages: 0x%x", receive);
    if (R_FAILED(rc)) say("end: 0x%x", rc);
    const char *wrong = start(INADDR_LOOPBACK) ? server_check() : "no server";
    if (wrong) say("FAILED afterwards: %s", wrong);
    server_stop();
}

static void phone(void) {
    if (!wifi_address() || !start(INADDR_ANY)) return;
    char url[128];
    server_address(url, sizeof url, host, "form");
    // Not in the file: it is an address in someone's home.
    printf("\nOn a phone in the same Wi-Fi, open\n\n    %s\n\nand log in as the page says.\nB: stop\n\n", url);
    consoleUpdate(NULL);
    while (appletMainLoop() && !server_seen().welcome_shown) {
        padUpdate(&pad);
        if (padGetButtonsDown(&pad) & HidNpadButton_B) break;
        consoleUpdate(NULL);
    }
    Seen seen = server_seen();
    // A moment for the phone to get all of the page.
    svcSleepThread(1000000000ULL);
    server_stop();
    result(PHONE, seen.welcome_shown && seen.cookies_kept ? "yes, with login and cookie" : seen.form_shown ? "yes, but no login" : "no");
}

static void menu(void) {
    printf("\n--------------------------------------------------\n");
    for (int i = 0; i < QUESTIONS; i++) printf("%-37s %s\n", questions[i], results[i][0] ? results[i] : "-");
    printf("\nA: log in with the hidden browser\nX: start the browser out of sight\nY: log in with a phone\n"
        "-: the browser uses %s, change that\n+: quit\n\n", over_wifi ? "the console's Wi-Fi address" : "127.0.0.1");
    printf("The answers are also in /switch/asobiyomi-browser-test.txt\n");
}

int main(void) {
    consoleInit(NULL);
    padConfigureInput(1, HidNpadStyleSet_NpadStandard);
    padInitializeDefault(&pad);
    Result network = socketInitializeDefault();
    nifmInitialize(NifmServiceType_User);

    AppletType type = appletGetAppletType();
    full = type == AppletType_Application || type == AppletType_SystemApplication;
    SetSysFirmwareVersion version;
    if (R_SUCCEEDED(setsysInitialize())) {
        if (R_SUCCEEDED(setsysGetFirmwareVersion(&version))) snprintf(firmware, sizeof firmware, "%s", version.display_version);
        setsysExit();
    }
    say("\nAsobiyomi browser test, firmware %s, %s", firmware, full ? "over a game" : "from the Album");
    if (R_FAILED(network)) say("FAILED: no network service: 0x%x", network);
    bool update = false;
    // An emulator without firmware says it is system 3.0.0, and stops at this question.
    if (hosversionAtLeast(4, 0, 0) && R_SUCCEEDED(nsvmInitialize())) {
        if (R_SUCCEEDED(nsvmNeedsUpdateVulnerability(&update)) && update)
            say("This console demands a system update. The browser may refuse to open because of that.");
        nsvmExit();
    }
    const char *wrong = start(INADDR_LOOPBACK) ? server_check() : "no server";
    server_stop();
    say(wrong ? "FAILED: the check without a browser: %s" : "The check without a browser: passed", wrong);

    menu();
    while (appletMainLoop()) {
        padUpdate(&pad);
        u64 down = padGetButtonsDown(&pad);
        if (down & HidNpadButton_Plus) break;
        if (down & HidNpadButton_A) login();
        if (down & HidNpadButton_X) hidden();
        if (down & HidNpadButton_Y) phone();
        if (down & HidNpadButton_Minus) over_wifi = !over_wifi;
        if (down & (HidNpadButton_A | HidNpadButton_X | HidNpadButton_Y | HidNpadButton_Minus)) menu();
        consoleUpdate(NULL);
    }
    say("closed");
    nifmExit();
    if (R_SUCCEEDED(network)) socketExit();
    consoleExit(NULL);
    return 0;
}
