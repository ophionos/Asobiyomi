// The page that the browser opens: an invented site, and in front of it a small relay (issue #29).
//
// The site wants a login. It answers with two cookies, one of them HttpOnly, and leads to a page that wants both back. The relay
// passes pages on to the browser and keeps the cookies for itself, as Asobiyomi would. Both are in this program: nothing leaves
// the console.
#pragma once
#include <netinet/in.h>
#include <stdbool.h>

typedef struct {
    // Requests with the right code, since the server started.
    int requests;
    bool form_shown, logged_in, welcome_shown, finished;
    // The word that the form asks for arrived: typing on the page works.
    bool typed;
    // Both of the site's cookies are here, and one of them is the HttpOnly one.
    bool cookies_kept;
    // The browser sent one of the site's cookies: then the relay leaked it.
    bool cookie_leaked;
    // The hidden page's script ran: it asked for this address.
    bool script_called;
    // What the browser calls itself.
    char agent[256];
} Seen;

// Listens on this address only (INADDR_LOOPBACK, or INADDR_ANY for a phone). Forgets what was seen before. False: see errno.
bool server_start(in_addr_t address);
void server_stop(void);
Seen server_seen(void);

// "http://host:port/code/page". The code is a new one at each start, and without it every page is a 404.
void server_address(char *out, size_t size, const char *host, const char *page);

// What the hidden page's script must work out.
#define SCRIPT_RESULT "sum=5050"

// Logs in without a browser, over the network. NULL if all went well, otherwise what didn't.
const char *server_check(void);
