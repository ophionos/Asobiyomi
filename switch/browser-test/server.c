#define _GNU_SOURCE
#include "server.h"

#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

#ifdef __SWITCH__
#include <switch.h>
static unsigned random_number(void) { return randomGet64(); }
#else
static unsigned random_number(void) {
    unsigned n = 0;
    FILE *f = fopen("/dev/urandom", "rb");
    if (f) {
        if (fread(&n, sizeof n, 1, f) != 1) n = 0;
        fclose(f);
    }
    return n;
}
#endif

#define PORT 8129
#define REQUEST_MAX 8192
// A browser opens several connections at once, and keeps some of them silent.
#define CONNECTIONS 8
#define SILENT_SECONDS 10

typedef struct {
    int socket;
    size_t length;
    time_t since;
    char text[REQUEST_MAX + 1];
} Connection;

static Connection connections[CONNECTIONS];
static int listener = -1;
static pthread_t thread;
static volatile bool stop;
static char code[16];
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static Seen seen;

// ---- The invented site ----

typedef struct {
    int status;
    const char *location, *body;
    // Two at most, as in Set-Cookie.
    const char *cookies[2];
} Answer;

#define PAGE(title, body)                                                                                                   \
    "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">"               \
    "<title>" title "</title><style>body{font:28px sans-serif;margin:40px;max-width:1100px}"                               \
    "input,button,a{font-size:32px;padding:12px;margin:8px 0;display:inline-block}</style></head><body>"                     \
    "<h1>" title "</h1>" body "</body></html>"

// Empty in the form, so that someone has to type it: user and password are there already.
#define WORD "manga"

static const char FORM[] = PAGE("Test login",
    "<p>An invented site. Nothing you type leaves this console.</p>"
    "<form method=\"post\" action=\"login\"><input name=\"user\" value=\"test\"><br>"
    "<input name=\"password\" type=\"password\" value=\"test\"><br>"
    "<label>Type the word <b>" WORD "</b> here:<br><input name=\"word\" autocomplete=\"off\"></label><br><button>Log in</button></form>");
static const char WELCOME[] = PAGE("You are logged in",
    "<p>The site got both of its cookies back.</p><p><a href=\"finished\">Back to the app</a></p>");
static const char FINISHED[] = PAGE("Finished", "<p>You can close this page now, and go on in the app.</p>");
static const char DENIED[] = PAGE("Not logged in", "<p><a href=\"form\">Try again</a></p>");
static const char MISSING[] = PAGE("No such page", "");
// The script reports in two ways: a request to the server, and the message channel between a page and the app. libnx puts a zero
// in place of a message's last letter, so that one is only a dot.
static const char HIDDEN[] = PAGE("Hidden page",
    "<script>var sum=0;for(var i=1;i<=100;i++)sum+=i;var text='sum='+sum;"
    "var x=new XMLHttpRequest();x.open('GET','script?'+text);x.send();"
    "function send(){try{window.nx.sendMessage(text+'.')}catch(e){}}send();setInterval(send,1000);</script>");

static Answer site(const char *method, const char *page, const char *cookies, const char *body) {
    if (!strcmp(page, "form")) return (Answer){.status = 200, .body = FORM};
    if (!strcmp(page, "login") && !strcmp(method, "POST")) {
        if (!strstr(body, "user=test") || !strstr(body, "password=test")) return (Answer){.status = 403, .body = DENIED};
        return (Answer){.status = 302, .location = "welcome", .body = "",
            .cookies = {"asobi_session=secret; Path=/; HttpOnly", "asobi_plain=open; Path=/"}};
    }
    if (!strcmp(page, "welcome")) {
        bool both = strstr(cookies, "asobi_session=secret") && strstr(cookies, "asobi_plain=open");
        return both ? (Answer){.status = 200, .body = WELCOME} : (Answer){.status = 403, .body = DENIED};
    }
    if (!strcmp(page, "finished")) return (Answer){.status = 200, .body = FINISHED};
    if (!strcmp(page, "hidden")) return (Answer){.status = 200, .body = HIDDEN};
    return (Answer){.status = 404, .body = MISSING};
}

// ---- The relay ----

static char jar[2][64];
static bool jar_http_only;

static void keep(const char *cookie) {
    size_t length = strcspn(cookie, ";");
    for (int i = 0; i < 2; i++) {
        if (jar[i][0]) continue;
        snprintf(jar[i], sizeof jar[i], "%.*s", (int)length, cookie);
        break;
    }
    if (strstr(cookie, "HttpOnly")) jar_http_only = true;
}

static void send_all(int socket, const char *text, size_t length) {
    while (length) {
        ssize_t n = send(socket, text, length, 0);
        if (n <= 0) return;
        text += n;
        length -= n;
    }
}

static void answer(int socket, const Answer *a) {
    const char *words = a->status == 200 ? "OK" : a->status == 302 ? "Found" : a->status == 403 ? "Forbidden" : "Not Found";
    char head[512];
    int n = snprintf(head, sizeof head,
        "HTTP/1.1 %d %s\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: %zu\r\nCache-Control: no-store\r\n"
        "Connection: close\r\n%s%s%s\r\n",
        a->status, words, strlen(a->body), a->location ? "Location: " : "", a->location ? a->location : "", a->location ? "\r\n" : "");
    send_all(socket, head, n);
    send_all(socket, a->body, strlen(a->body));
}

// The value of a header, or an empty text.
static void header(const char *text, const char *name, char *out, size_t size) {
    out[0] = 0;
    for (const char *line = strstr(text, "\r\n"); line && line[2] != '\r'; line = strstr(line + 2, "\r\n")) {
        const char *at = line + 2;
        if (strncasecmp(at, name, strlen(name)) || at[strlen(name)] != ':') continue;
        at += strlen(name) + 1;
        at += strspn(at, " ");
        snprintf(out, size, "%.*s", (int)strcspn(at, "\r\n"), at);
        return;
    }
}

// Whether all of the request is there.
static bool complete(const char *text) {
    const char *body = strstr(text, "\r\n\r\n");
    char length[16];
    header(text, "Content-Length", length, sizeof length);
    return body && strlen(body + 4) >= strtoul(length, NULL, 10);
}

static void serve(int socket, const char *text) {
    char method[8] = "", path[128] = "", cookies[256], agent[sizeof seen.agent], sent[132];
    Answer a = {.status = 404, .body = MISSING};
    sscanf(text, "%7s %127s", method, path);
    size_t length = strlen(code);
    if (path[0] != '/' || strncmp(path + 1, code, length) || path[length + 1] != '/') {
        answer(socket, &a);
        return;
    }
    const char *page = path + length + 2;
    header(text, "Cookie", cookies, sizeof cookies);
    header(text, "User-Agent", agent, sizeof agent);

    snprintf(sent, sizeof sent, "%s; %s", jar[0], jar[1]);
    if (!strcmp(page, "script?" SCRIPT_RESULT)) a = (Answer){.status = 200, .body = ""};
    else a = site(method, page, sent, strstr(text, "\r\n\r\n") + 4);
    for (int i = 0; i < 2; i++)
        if (a.cookies[i]) keep(a.cookies[i]);

    pthread_mutex_lock(&lock);
    seen.requests++;
    if (agent[0]) strcpy(seen.agent, agent);
    if (strstr(cookies, "asobi_")) seen.cookie_leaked = true;
    if (!strcmp(page, "form")) seen.form_shown = true;
    if (a.location) seen.logged_in = true;
    // Keyboards like to begin with a capital, and to add a space.
    if (a.location && strcasestr(strstr(text, "\r\n\r\n"), "word=" WORD)) seen.typed = true;
    if (!strcmp(page, "welcome") && a.status == 200) seen.welcome_shown = true;
    if (!strcmp(page, "finished")) seen.finished = true;
    if (!strncmp(page, "script?", 7) && a.status == 200) seen.script_called = true;
    seen.cookies_kept = jar[0][0] && jar[1][0] && jar_http_only;
    pthread_mutex_unlock(&lock);
    answer(socket, &a);
}

static void drop(Connection *c) {
    close(c->socket);
    c->socket = -1;
}

static void *run(void *unused) {
    (void)unused;
    while (!stop) {
        // Only open ones: the Switch's network service may refuse a list with a -1 in it, which Linux skips.
        struct pollfd wait[CONNECTIONS + 1] = {{.fd = listener, .events = POLLIN}};
        int places[CONNECTIONS] = {0}, count = 1;
        for (int i = 0; i < CONNECTIONS; i++) {
            if (connections[i].socket < 0) continue;
            places[i] = count;
            wait[count++] = (struct pollfd){.fd = connections[i].socket, .events = POLLIN};
        }
        if (poll(wait, count, 100) < 0) {
            usleep(100000);
            continue;
        }
        for (int i = 0; i < CONNECTIONS; i++) {
            Connection *c = &connections[i];
            if (c->socket < 0) continue;
            if (!wait[places[i]].revents) {
                if (time(NULL) - c->since > SILENT_SECONDS) drop(c);
                continue;
            }
            ssize_t n = recv(c->socket, c->text + c->length, REQUEST_MAX - c->length, 0);
            if (n > 0) {
                c->length += n;
                c->text[c->length] = 0;
            }
            bool done = n > 0 && complete(c->text);
            if (done) serve(c->socket, c->text);
            // Ended, or longer than any request to these pages.
            if (done || n <= 0 || c->length == REQUEST_MAX) drop(c);
        }
        if (!(wait[0].revents & POLLIN)) continue;
        int socket = accept(listener, NULL, NULL);
        if (socket < 0) continue;
        // A free place, or that of the one who has been silent longest.
        Connection *c = &connections[0];
        for (int i = 0; i < CONNECTIONS && c->socket >= 0; i++)
            if (connections[i].socket < 0 || connections[i].since < c->since) c = &connections[i];
        if (c->socket >= 0) drop(c);
        struct timeval limit = {.tv_sec = 5};
        setsockopt(socket, SOL_SOCKET, SO_SNDTIMEO, &limit, sizeof limit);
        c->socket = socket;
        c->length = 0;
        c->text[0] = 0;
        c->since = time(NULL);
    }
    for (int i = 0; i < CONNECTIONS; i++)
        if (connections[i].socket >= 0) drop(&connections[i]);
    return NULL;
}

bool server_start(in_addr_t address) {
    server_stop();
    listener = socket(AF_INET, SOCK_STREAM, 0);
    if (listener < 0) return false;
    int yes = 1;
    setsockopt(listener, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof yes);
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons(PORT), .sin_addr.s_addr = htonl(address)};
    snprintf(code, sizeof code, "%06u", random_number() % 1000000);
    memset(jar, 0, sizeof jar);
    jar_http_only = false;
    memset(&seen, 0, sizeof seen);
    for (int i = 0; i < CONNECTIONS; i++) connections[i].socket = -1;
    stop = false;
    if (!bind(listener, (struct sockaddr *)&at, sizeof at) && !listen(listener, 8)) {
        int error = pthread_create(&thread, NULL, run, NULL);
        if (!error) return true;
        errno = error;
    }
    int error = errno;
    close(listener);
    listener = -1;
    errno = error;
    return false;
}

void server_stop(void) {
    if (listener < 0) return;
    stop = true;
    pthread_join(thread, NULL);
    close(listener);
    listener = -1;
}

Seen server_seen(void) {
    pthread_mutex_lock(&lock);
    Seen now = seen;
    pthread_mutex_unlock(&lock);
    return now;
}

void server_address(char *out, size_t size, const char *host, const char *page) {
    snprintf(out, size, "http://%s:%d/%s/%s", host, PORT, code, page);
}

// ---- The check without a browser ----

static bool ask(const char *method, const char *page, const char *body, char *out, size_t size) {
    int s = socket(AF_INET, SOCK_STREAM, 0);
    if (s < 0) return false;
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons(PORT), .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    size_t length = 0;
    if (!connect(s, (struct sockaddr *)&at, sizeof at)) {
        char text[256];
        int n = snprintf(text, sizeof text, "%s /%s/%s HTTP/1.1\r\nHost: test\r\nContent-Length: %zu\r\n\r\n%s", method, code, page,
            strlen(body), body);
        send_all(s, text, n);
        ssize_t got;
        // Many short looks, 5 seconds in all: in the emulator one long wait holds up the server's calls too, and it takes the
        // seconds of SO_RCVTIMEO for milliseconds.
        for (int i = 0; i < 500 && length < size - 1; i++) {
            struct pollfd wait = {.fd = s, .events = POLLIN};
            if (poll(&wait, 1, 0) <= 0) {
                usleep(10000);
                continue;
            }
            got = recv(s, out + length, size - 1 - length, 0);
            if (got <= 0) break;
            length += got;
        }
    }
    out[length] = 0;
    close(s);
    return length > 0;
}

const char *server_check(void) {
    static char text[4096];
    if (!ask("GET", "form", "", text, sizeof text)) return "the page can't be reached";
    if (!strstr(text, " 200 ")) return "the form isn't shown";
    if (!ask("GET", "welcome", "", text, sizeof text) || !strstr(text, " 403 ")) return "it lets people in without a login";
    if (!ask("POST", "login", "user=test&password=test", text, sizeof text)) return "no answer to the login";
    if (!strstr(text, " 302 ") || !strstr(text, "Location: welcome")) return "the login fails";
    if (strstr(text, "Set-Cookie")) return "the relay passes cookies on";
    if (!ask("GET", "welcome", "", text, sizeof text) || !strstr(text, " 200 ")) return "the cookies weren't kept";
    return server_seen().cookies_kept ? NULL : "a cookie is missing";
}
