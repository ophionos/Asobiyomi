// The C layer between the test app and the system: thread pointers for Rust, HTTP through the console's curl, the
// text console, buttons and memory numbers.
#include <curl/curl.h>
#include <malloc.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <switch.h>

// ---- Thread-locals for Rust -----------------------------------------------------------------------------------
//
// libnx keeps a thread's TLS pointer in its own structure and never loads tpidr_el0, but Rust's thread-locals read
// that register. So it is set for the main thread before main, and for each new thread before its start routine
// (pthread_create is wrapped by the linker). Adapted from wotlk-nx's tls.c (MIT or Apache-2.0, see CREDITS.md).

extern void* __aarch64_read_tp(void);
extern int __real_pthread_create(pthread_t* thread, const pthread_attr_t* attr, void* (*start)(void*), void* arg);
int __wrap_pthread_create(pthread_t* thread, const pthread_attr_t* attr, void* (*start)(void*), void* arg);

static inline void set_thread_pointer(void) {
    void* tp = __aarch64_read_tp();
    __asm__ volatile("msr tpidr_el0, %0" ::"r"(tp));
}

extern __thread unsigned long asobi_tls_first[64];  // tls_first.c

__attribute__((constructor(101))) static void main_thread_pointer(void) {
    set_thread_pointer();
    // Used here so that the linker keeps it.
    __asm__ volatile("" ::"r"(asobi_tls_first));
}

typedef struct {
    void* (*start)(void*);
    void* arg;
} Start;

static void* trampoline(void* p) {
    Start s = *(Start*)p;
    free(p);
    set_thread_pointer();
    return s.start(s.arg);
}

int __wrap_pthread_create(pthread_t* thread, const pthread_attr_t* attr, void* (*start)(void*), void* arg) {
    Start* s = malloc(sizeof(Start));
    if (!s) return 11;  // EAGAIN
    s->start = start;
    s->arg = arg;
    int r = __real_pthread_create(thread, attr, trampoline, s);
    if (r != 0) free(s);
    return r;
}

// ---- Screen, buttons, memory ----------------------------------------------------------------------------------

static PadState pad;
static bool network;

// Returns 1 if the network could be opened.
int asobi_init(void) {
    consoleInit(NULL);
    padConfigureInput(1, HidNpadStyleSet_NpadStandard);
    padInitializeDefault(&pad);
    network = R_SUCCEEDED(socketInitializeDefault());
    curl_global_init(CURL_GLOBAL_DEFAULT);
    return network;
}

void asobi_exit(void) {
    curl_global_cleanup();
    if (network) socketExit();
    consoleExit(NULL);
}

void asobi_draw(void) {
    fflush(stdout);
    consoleUpdate(NULL);
}

// Waits for a button: 'a', 'x', 'y' or '+'. 0 when the system asks the app to close.
int asobi_wait_button(void) {
    while (appletMainLoop()) {
        padUpdate(&pad);
        u64 down = padGetButtonsDown(&pad);
        if (down & HidNpadButton_A) return 'a';
        if (down & HidNpadButton_X) return 'x';
        if (down & HidNpadButton_Y) return 'y';
        if (down & HidNpadButton_Plus) return '+';
        consoleUpdate(NULL);
    }
    return 0;
}

// 1 when started over a game (full memory), 0 from the Album.
int asobi_full_memory(void) {
    AppletType t = appletGetAppletType();
    return t == AppletType_Application || t == AppletType_SystemApplication;
}

extern char* fake_heap_start;
extern char* fake_heap_end;
size_t asobi_heap_total(void) { return (size_t)(fake_heap_end - fake_heap_start); }
size_t asobi_heap_used(void) { return (size_t)mallinfo().uordblks; }

void asobi_random(void* out, size_t length) { randomGet(out, length); }

// ---- HTTP -----------------------------------------------------------------------------------------------------

#define MAX_BODY (64u << 20)

typedef struct {
    char* data;
    size_t length, capacity, limit;
} Buffer;

typedef struct {
    long status;
    Buffer body;
    Buffer headers;  // "Name: value\r\n" lines of the last answer
    char* final_url;
    char error[CURL_ERROR_SIZE];
} AsobiResponse;

static bool append(Buffer* b, const char* data, size_t n) {
    if (n > b->limit - b->length) return false;
    if (b->length + n > b->capacity) {
        size_t capacity = b->capacity ? b->capacity * 2 : 16384;
        while (capacity < b->length + n) capacity *= 2;
        char* grown = realloc(b->data, capacity);
        if (!grown) return false;
        b->data = grown;
        b->capacity = capacity;
    }
    memcpy(b->data + b->length, data, n);
    b->length += n;
    return true;
}

static size_t on_body(char* data, size_t size, size_t count, void* user) {
    return append(&((AsobiResponse*)user)->body, data, size * count) ? size * count : 0;
}

static size_t on_header(char* data, size_t size, size_t count, void* user) {
    AsobiResponse* r = user;
    size_t n = size * count;
    if (n >= 5 && memcmp(data, "HTTP/", 5) == 0) {
        r->headers.length = 0;  // another answer after a redirect: keep only the last one's headers
        return n;
    }
    return append(&r->headers, data, n) ? n : 0;
}

// Performs one request and waits. Returns 0 on success (any HTTP status), else curl's error code with a text in
// out->error. Call asobi_http_free afterwards either way.
int asobi_http(const char* method, const char* url, const char* const* headers, size_t header_count,
               const char* body, size_t body_length, AsobiResponse* out) {
    memset(out, 0, sizeof *out);
    out->body.limit = MAX_BODY;
    out->headers.limit = 256 << 10;
    CURL* curl = curl_easy_init();
    if (!curl) {
        snprintf(out->error, sizeof out->error, "curl could not start");
        return -1;
    }
    struct curl_slist* list = NULL;
    for (size_t i = 0; i < header_count; i++) {
        // curl asks for what it can unpack itself (CURLOPT_ACCEPT_ENCODING).
        if (strncasecmp(headers[i], "accept-encoding:", 16) == 0) continue;
        struct curl_slist* grown = curl_slist_append(list, headers[i]);
        if (grown) list = grown;
    }
    curl_easy_setopt(curl, CURLOPT_URL, url);
    curl_easy_setopt(curl, CURLOPT_HTTPHEADER, list);
    curl_easy_setopt(curl, CURLOPT_ERRORBUFFER, out->error);
    curl_easy_setopt(curl, CURLOPT_WRITEFUNCTION, on_body);
    curl_easy_setopt(curl, CURLOPT_WRITEDATA, out);
    curl_easy_setopt(curl, CURLOPT_HEADERFUNCTION, on_header);
    curl_easy_setopt(curl, CURLOPT_HEADERDATA, out);
    curl_easy_setopt(curl, CURLOPT_ACCEPT_ENCODING, "");
    curl_easy_setopt(curl, CURLOPT_FOLLOWLOCATION, 1L);
    curl_easy_setopt(curl, CURLOPT_MAXREDIRS, 10L);
    curl_easy_setopt(curl, CURLOPT_PROTOCOLS, (long)(CURLPROTO_HTTP | CURLPROTO_HTTPS));
    curl_easy_setopt(curl, CURLOPT_REDIR_PROTOCOLS, (long)(CURLPROTO_HTTP | CURLPROTO_HTTPS));
    curl_easy_setopt(curl, CURLOPT_CONNECTTIMEOUT, 15L);
    curl_easy_setopt(curl, CURLOPT_TIMEOUT, 60L);
    curl_easy_setopt(curl, CURLOPT_NOSIGNAL, 1L);
    if (strcmp(method, "HEAD") == 0) {
        curl_easy_setopt(curl, CURLOPT_NOBODY, 1L);
    } else if (strcmp(method, "POST") == 0) {
        curl_easy_setopt(curl, CURLOPT_POST, 1L);
    } else if (strcmp(method, "GET") != 0) {
        curl_easy_setopt(curl, CURLOPT_CUSTOMREQUEST, method);
    }
    if (body_length > 0 || strcmp(method, "POST") == 0) {
        curl_easy_setopt(curl, CURLOPT_POSTFIELDSIZE_LARGE, (curl_off_t)body_length);
        curl_easy_setopt(curl, CURLOPT_POSTFIELDS, body_length ? body : "");
    }
    CURLcode code = curl_easy_perform(curl);
    if (code == CURLE_OK) {
        const char* last = NULL;
        curl_easy_getinfo(curl, CURLINFO_RESPONSE_CODE, &out->status);
        curl_easy_getinfo(curl, CURLINFO_EFFECTIVE_URL, &last);
        out->final_url = strdup(last ? last : url);
    } else if (!out->error[0]) {
        snprintf(out->error, sizeof out->error, "%s", curl_easy_strerror(code));
    }
    curl_slist_free_all(list);
    curl_easy_cleanup(curl);
    return (int)code;
}

void asobi_http_free(AsobiResponse* r) {
    free(r->body.data);
    free(r->headers.data);
    free(r->final_url);
    memset(r, 0, sizeof *r);
}
