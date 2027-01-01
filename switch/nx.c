// The C layer between the core and the system: thread pointers and cores for threads, and memory numbers.
#include <malloc.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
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

// New threads would all run beside the interface on the first core. An application may use three: the others go to the second and
// third, in turn. From the Album this isn't allowed, and they stay where they are.
static void leave_the_first_core(void) {
    static _Atomic int turn;
    svcSetThreadCoreMask(CUR_THREAD_HANDLE, 1 + (turn++ & 1), 0x6);
}

typedef struct {
    void* (*start)(void*);
    void* arg;
} Start;

static void* trampoline(void* p) {
    Start s = *(Start*)p;
    free(p);
    set_thread_pointer();
    leave_the_first_core();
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

// Ryubing lets an ended thread run a little longer than the system says, sometimes until after its stack is gone, and then ends
// with an error. On a console an ended thread is ended, and this only costs a moment.
extern Result __real_threadClose(Thread* t);
Result __wrap_threadClose(Thread* t);
Result __wrap_threadClose(Thread* t) {
    svcSleepThread(10 * 1000 * 1000);
    return __real_threadClose(t);
}

// ---- Memory ---------------------------------------------------------------------------------------------------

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

// What mbedTLS asks for (mbedtls.sh).
int mbedtls_hardware_poll(void* data, unsigned char* out, size_t length, size_t* written);
int mbedtls_hardware_poll(void* data, unsigned char* out, size_t length, size_t* written) {
    (void)data;
    randomGet(out, length);
    *written = length;
    return 0;
}
int64_t mbedtls_ms_time(void);
int64_t mbedtls_ms_time(void) { return armTicksToNs(armGetSystemTick()) / 1000000; }

// ---- Network --------------------------------------------------------------------------------------------------

// Whether the console is connected to the internet. startup.c opened the service.
int asobi_online(void) {
    NifmInternetConnectionStatus status = 0;
    if (R_FAILED(nifmGetInternetConnectionStatus(NULL, NULL, &status))) return 0;
    return status == NifmInternetConnectionStatus_Connected;
}

// Its address in the Wi-Fi, in the order it is written. 0: it has none.
uint32_t asobi_address(void) {
    u32 address = 0;
    return R_SUCCEEDED(nifmGetCurrentIpAddress(&address)) ? address : 0;
}

// ---- The app's own file ---------------------------------------------------------------------------------------

extern int __system_argc;
extern char** __system_argv;

// What the Homebrew Menu started, such as "sdmc:/switch/asobiyomi.nro", or NULL. romfsInit opens the same.
const char* asobi_own_file(void) { return __system_argc > 0 && __system_argv ? __system_argv[0] : NULL; }

// Bytes on the SD card, or -1.
int64_t asobi_free_space(void) {
    FsFileSystem* card = fsdevGetDeviceFileSystem("sdmc");
    s64 bytes = 0;
    return card && R_SUCCEEDED(fsFsGetFreeSpace(card, "/", &bytes)) ? bytes : -1;
}

// ---- For the benchmarks ---------------------------------------------------------------------------------------

// How the console runs, such as "firmware 19.0.1, in the dock, processor at 1020 MHz". The speed is measured: each of these additions
// waits for the one before, so it takes one tick.
void asobi_console(char* out, size_t size) {
    u32 version = hosversionGet();
    u64 rounds = 4000000, sum = 0, start = armGetSystemTick();
    __asm__ volatile("1:\n"
                     ".rept 32\n"
                     "add %0, %0, #1\n"
                     ".endr\n"
                     "subs %1, %1, #1\n"
                     "b.ne 1b\n" : "+r"(sum), "+r"(rounds) : : "cc");
    u64 time = armTicksToNs(armGetSystemTick() - start);
    snprintf(out, size, "firmware %u.%u.%u, %s, processor at about %u MHz", HOSVER_MAJOR(version), HOSVER_MINOR(version), HOSVER_MICRO(version),
             appletGetOperationMode() == AppletOperationMode_Console ? "in the dock" : "in the hand", (unsigned)(time ? sum * 1000 / time : 0));
}
