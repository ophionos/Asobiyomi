// One HTTP client for one thread, on curl. It keeps connections open, and asks `stop` 20 times a second whether to go on: it hears how
// many bytes have come.
#include <curl/curl.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

typedef struct {
    char *data;
    size_t length, capacity, limit;
    bool full;
} Buffer;

// Must match lib.rs. 256 is CURL_ERROR_SIZE.
typedef struct {
    long status;
    Buffer body;
    Buffer headers;  // "Name: value\r\n" lines of the last answer
    char *final_url;
    char *next_url;  // where the answer leads, when redirects aren't followed
    char error[CURL_ERROR_SIZE];
} Response;

typedef struct {
    CURLM *multi;
    CURL *easy;
    const char *certificates;  // PEM, kept by the caller
    size_t certificates_length;
    char *proxy;
} Client;

#define STOPPED (-1)
#define NO_CURL (-2)

static bool append(Buffer *b, const char *data, size_t n) {
    if (n > b->limit - b->length) {
        b->full = true;
        return false;
    }
    if (b->length + n > b->capacity) {
        size_t capacity = b->capacity ? b->capacity * 2 : 16384;
        while (capacity < b->length + n) capacity *= 2;
        char *grown = realloc(b->data, capacity);
        if (!grown) {
            b->full = true;
            return false;
        }
        b->data = grown;
        b->capacity = capacity;
    }
    memcpy(b->data + b->length, data, n);
    b->length += n;
    return true;
}

static size_t on_body(char *data, size_t size, size_t count, void *user) {
    return append(&((Response *)user)->body, data, size * count) ? size * count : 0;
}

static size_t on_header(char *data, size_t size, size_t count, void *user) {
    Response *r = user;
    size_t n = size * count;
    if (n >= 5 && memcmp(data, "HTTP/", 5) == 0) {
        r->headers.length = 0;  // another answer after a redirect: keep only the last one's headers
        return n;
    }
    return append(&r->headers, data, n) ? n : 0;
}

int asobi_net_init(void) { return (int)curl_global_init(CURL_GLOBAL_DEFAULT); }

void asobi_net_close(Client *c) {
    if (!c) return;
    if (c->easy) curl_easy_cleanup(c->easy);
    if (c->multi) curl_multi_cleanup(c->multi);
    free(c->proxy);
    free(c);
}

Client *asobi_net_open(const char *certificates, size_t certificates_length, const char *proxy) {
    Client *c = calloc(1, sizeof *c);
    if (!c) return NULL;
    c->certificates = certificates;
    c->certificates_length = certificates_length;
    c->multi = curl_multi_init();
    c->easy = curl_easy_init();
    c->proxy = proxy ? strdup(proxy) : NULL;
    if (!c->multi || !c->easy || (proxy && !c->proxy)) {
        asobi_net_close(c);
        return NULL;
    }
    curl_multi_setopt(c->multi, CURLMOPT_MAXCONNECTS, 6L);
    return c;
}

// Performs one request and waits. Returns 0 for any answer, STOPPED, NO_CURL, or curl's error code with a text in out->error.
// Call asobi_net_free afterwards either way. `fresh`: don't use a connection that is already open.
// `stay`: don't follow redirects. `resolved`: what CURLOPT_RESOLVE wants to know about the site's name, or NULL.
int asobi_net_fetch(Client *c, const char *method, const char *url, const char *const *headers, size_t header_count,
                    const char *body, size_t body_length, size_t limit, int fresh, int stay, const char *resolved,
                    int (*stop)(void *, size_t), void *stop_data,
                    Response *out) {
    memset(out, 0, sizeof *out);
    out->body.limit = limit;
    out->headers.limit = 256 << 10;
    CURL *easy = c->easy;
    // Forgets the last request, not the open connections: those belong to `multi`.
    curl_easy_reset(easy);
    struct curl_slist *list = NULL;
    for (size_t i = 0; i < header_count; i++) {
        // curl asks for what it can unpack itself (CURLOPT_ACCEPT_ENCODING).
        if (strncasecmp(headers[i], "accept-encoding:", 16) == 0) continue;
        struct curl_slist *grown = curl_slist_append(list, headers[i]);
        if (grown) list = grown;
    }
    struct curl_slist *names = resolved ? curl_slist_append(NULL, resolved) : NULL;
    if (names) curl_easy_setopt(easy, CURLOPT_RESOLVE, names);
    struct curl_blob certificates = {(void *)c->certificates, c->certificates_length, CURL_BLOB_NOCOPY};
    curl_easy_setopt(easy, CURLOPT_URL, url);
    curl_easy_setopt(easy, CURLOPT_HTTPHEADER, list);
    curl_easy_setopt(easy, CURLOPT_ERRORBUFFER, out->error);
    curl_easy_setopt(easy, CURLOPT_WRITEFUNCTION, on_body);
    curl_easy_setopt(easy, CURLOPT_WRITEDATA, out);
    curl_easy_setopt(easy, CURLOPT_HEADERFUNCTION, on_header);
    curl_easy_setopt(easy, CURLOPT_HEADERDATA, out);
    curl_easy_setopt(easy, CURLOPT_SUPPRESS_CONNECT_HEADERS, 1L);
    curl_easy_setopt(easy, CURLOPT_ACCEPT_ENCODING, "");
    curl_easy_setopt(easy, CURLOPT_CAINFO_BLOB, &certificates);
    curl_easy_setopt(easy, CURLOPT_FOLLOWLOCATION, stay ? 0L : 1L);
    curl_easy_setopt(easy, CURLOPT_MAXREDIRS, 10L);
    curl_easy_setopt(easy, CURLOPT_PROTOCOLS_STR, "http,https");
    curl_easy_setopt(easy, CURLOPT_REDIR_PROTOCOLS_STR, "http,https");
    curl_easy_setopt(easy, CURLOPT_CONNECTTIMEOUT, 15L);
    // Nothing for 30 seconds, or not done after 3 minutes.
    curl_easy_setopt(easy, CURLOPT_LOW_SPEED_LIMIT, 1L);
    curl_easy_setopt(easy, CURLOPT_LOW_SPEED_TIME, 30L);
    curl_easy_setopt(easy, CURLOPT_TIMEOUT, 180L);
    curl_easy_setopt(easy, CURLOPT_NOSIGNAL, 1L);
    // A name lookup can't be interrupted. This leaves it behind instead of waiting for it.
    curl_easy_setopt(easy, CURLOPT_QUICK_EXIT, 1L);
    curl_easy_setopt(easy, CURLOPT_FRESH_CONNECT, (long)fresh);
    if (c->proxy) curl_easy_setopt(easy, CURLOPT_PROXY, c->proxy);
    if (strcmp(method, "HEAD") == 0) {
        curl_easy_setopt(easy, CURLOPT_NOBODY, 1L);
    } else if (strcmp(method, "POST") == 0) {
        curl_easy_setopt(easy, CURLOPT_POST, 1L);
    } else if (strcmp(method, "GET") != 0) {
        curl_easy_setopt(easy, CURLOPT_CUSTOMREQUEST, method);
    }
    if (body_length > 0 || strcmp(method, "POST") == 0) {
        curl_easy_setopt(easy, CURLOPT_POSTFIELDSIZE_LARGE, (curl_off_t)body_length);
        curl_easy_setopt(easy, CURLOPT_POSTFIELDS, body_length ? body : "");
    }

    int code = NO_CURL;
    if (curl_multi_add_handle(c->multi, easy) == CURLM_OK) {
        int running = 1;
        while (running) {
            if (stop(stop_data, out->body.length)) {
                code = STOPPED;
                break;
            }
            if (curl_multi_perform(c->multi, &running) != CURLM_OK) break;
            if (running && curl_multi_poll(c->multi, NULL, 0, 50, NULL) != CURLM_OK) break;
        }
        int left;
        for (CURLMsg *m; (m = curl_multi_info_read(c->multi, &left));)
            if (m->msg == CURLMSG_DONE && code != STOPPED) code = (int)m->data.result;
        if (code == 0) {
            const char *last = NULL;
            curl_easy_getinfo(easy, CURLINFO_RESPONSE_CODE, &out->status);
            curl_easy_getinfo(easy, CURLINFO_EFFECTIVE_URL, &last);
            out->final_url = strdup(last ? last : url);
            const char *next = NULL;
            curl_easy_getinfo(easy, CURLINFO_REDIRECT_URL, &next);
            out->next_url = next ? strdup(next) : NULL;
        }
        curl_multi_remove_handle(c->multi, easy);
    }
    if (code > 0 && !out->error[0]) snprintf(out->error, sizeof out->error, "%s", curl_easy_strerror((CURLcode)code));
    // The list and the buffers are gone after this call.
    curl_easy_reset(easy);
    curl_slist_free_all(list);
    curl_slist_free_all(names);
    return code;
}

void asobi_net_free(Response *r) {
    free(r->body.data);
    free(r->headers.data);
    free(r->final_url);
    free(r->next_url);
    memset(r, 0, sizeof *r);
}
