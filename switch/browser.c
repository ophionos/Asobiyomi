// The console's own browser, hidden in the system (#29): shows one address, and comes back when the user or the app closes it.
// `state` says with 2 that the app wants it closed; without one, only the user closes it.
#include <string.h>
#include <switch.h>

unsigned asobi_browser(const char* url, int (*state)(void));

typedef struct {
    WebCommonConfig config;
    int (*state)(void);
    volatile bool gone;
} Browser;

// The thread that shows the browser waits for it, so another one closes it once the login has ended.
static void close_at_the_end(void* arg) {
    Browser* b = arg;
    while (!b->gone && b->state() != 2) svcSleepThread(100000000ULL);
    // A moment to show the last page, in case it can't be closed.
    for (int i = 0; i < 5 && !b->gone; i++) svcSleepThread(100000000ULL);
    if (!b->gone) webConfigRequestExit(&b->config);
}

// Returns the system's result, which is an error in some cases where the browser worked. It needs the memory of a game.
unsigned asobi_browser(const char* url, int (*state)(void)) {
    static Browser b;
    static WebCommonReply reply;
    memset(&b, 0, sizeof b);
    memset(&reply, 0, sizeof reply);
    b.state = state;
    Result rc = webPageCreate(&b.config, url);
    // It opens no page that isn't on this list.
    if (R_SUCCEEDED(rc)) rc = webConfigSetWhitelist(&b.config, ".*");
    if (R_FAILED(rc)) return rc;
    Thread closer;
    bool watched = state && R_SUCCEEDED(threadCreate(&closer, close_at_the_end, &b, NULL, 0x4000, 0x2C, -2));
    if (watched && R_FAILED(threadStart(&closer))) {
        threadClose(&closer);
        watched = false;
    }
    rc = webConfigShow(&b.config, &reply);
    b.gone = true;
    if (watched) {
        threadWaitForExit(&closer);
        threadClose(&closer);
    }
    return rc;
}
