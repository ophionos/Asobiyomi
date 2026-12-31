// The Rust core's C interface (crates/asobi-core/src/ffi.rs). Requests and events are JSON: crates/asobi-core/src/lib.rs
// lists them. Every text is UTF-8 and ends with a zero byte.
#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#ifdef __SWITCH__
// Before asobi_start: tells the core about the console's network and memory (switch/core).
void asobi_switch_prepare(void);
#endif

// Starts the core. It writes only inside `dir`. Returns 1 if it runs.
int asobi_start(const char* dir);
// Cancels what is running, waits for it and closes the log.
void asobi_stop(void);

// Returns at once with the request's number, or 0 when the core doesn't run.
uint64_t asobi_request(const char* json);
void asobi_cancel(uint64_t id);

// The next event, or NULL. Never waits. Give the text back with asobi_free_event.
char* asobi_next_event(void);
void asobi_free_event(char* event);

// The data of an event with "bytes": that many bytes, or NULL. Give it back with asobi_free_bytes.
uint8_t* asobi_take_bytes(uint64_t id);
void asobi_free_bytes(uint8_t* bytes, size_t size);

// A login in a browser: 0 before the browser has asked for anything, 1 while it is used, 2 after the end. For any thread.
int asobi_login_state(void);

// A line for log.txt.
void asobi_log(const char* text);

#ifdef __cplusplus
}
#endif
