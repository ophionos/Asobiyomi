// The server on a PC, for test.sh. It checks itself, then prints an address and serves until its input ends. Then it says what it saw.
#include "server.h"

#include <signal.h>
#include <stdio.h>

int main(void) {
    signal(SIGPIPE, SIG_IGN);
    const char *wrong = server_start(INADDR_LOOPBACK) ? server_check() : "no server";
    if (wrong) {
        printf("FAILED: %s\n", wrong);
        return 1;
    }
    char url[128];
    if (!server_start(INADDR_LOOPBACK)) return 1;
    server_address(url, sizeof url, "127.0.0.1", "");
    printf("%s\n", url);
    fflush(stdout);
    while (getchar() != EOF) {}
    Seen s = server_seen();
    server_stop();
    printf("requests=%d form=%d login=%d welcome=%d typed=%d kept=%d leaked=%d script=%d agent=%s\n", s.requests, s.form_shown, s.logged_in,
        s.welcome_shown, s.typed, s.cookies_kept, s.cookie_leaked, s.script_called, s.agent);
}
