// Writes crash.txt, which the next start tells the user about (crates/asobi-core/src/last_run.rs), when
// - a thread does something the processor refuses, such as reading from address 0: libnx calls its handler;
// - libnx or deko3d gives up, for instance because there is no memory for a picture: they call diagAbortWithResult;
// - anything else gives up: Rust without memory, or after a panic, and C++ call abort (wrapped by the linker).
// Afterwards the console shows its own error screen.
//
// Addresses are written as places in the program: `aarch64-none-elf-addr2line -f -C -e asobiyomi.elf 0x...` names the function.
#include <stdio.h>
#include <string.h>
#include <switch.h>

alignas(16) u8 __nx_exception_stack[0x8000];
u64 __nx_exception_stack_size = sizeof(__nx_exception_stack);

static char text[4096];
static size_t length;

#define SAY(...) length += snprintf(text + length, length < sizeof(text) ? sizeof(text) - length : 0, __VA_ARGS__)

static bool readable(u64 address) {
    MemoryInfo info;
    u32 page;
    return (address & 7) == 0 && R_SUCCEEDED(svcQueryMemory(&info, &page, address)) && (info.perm & Perm_R)
        && address + 16 <= info.addr + info.size;
}

size_t asobi_heap_total(void);
size_t asobi_heap_used(void);

// A crash while writing, or of a second thread.
static bool first(void) {
    static bool busy;
    return !__atomic_exchange_n(&busy, true, __ATOMIC_SEQ_CST);
}

static u64 program_start(void) {
    MemoryInfo program = {0};
    u32 page;
    svcQueryMemory(&program, &page, (u64)&program_start);
    return program.addr;
}

static void say_callers(u64 frame, u64 start) {
    for (int i = 0; i < 32 && readable(frame); i++) {
        const u64 *pair = (const u64 *)frame;
        if (pair[1] < start) break;
        SAY("from 0x%lx\n", (unsigned long)(pair[1] - start));
        if (pair[0] <= frame) break;
        frame = pair[0];
    }
}

static void save(void) {
    if (length >= sizeof(text)) length = sizeof(text) - 1;
    // Not with stdio: the crashed thread may hold its locks.
    FsFileSystem *card = fsdevGetDeviceFileSystem("sdmc");
    FsFile file;
    static char path[FS_MAX_PATH] = "/switch/asobiyomi/crash.txt";
    if (!card) return;
    fsFsDeleteFile(card, path);
    if (R_FAILED(fsFsCreateFile(card, path, length, 0)) || R_FAILED(fsFsOpenFile(card, path, FsOpenMode_Write, &file))) return;
    fsFileWrite(&file, 0, text, length, FsWriteOption_Flush);
    fsFileClose(&file);
    fsdevCommitDevice("sdmc");
}

void __libnx_exception_handler(ThreadExceptionDump *dump) {
    if (!first()) return;
    const u64 start = program_start();
    SAY("Asobiyomi " APP_VERSION " crashed, reason 0x%x, address 0x%lx\n", (unsigned)dump->error_desc, (unsigned long)dump->far.x);
    SAY("at 0x%lx\nfrom 0x%lx\n", (unsigned long)(dump->pc.x - start), (unsigned long)(dump->lr.x - start));
    say_callers(dump->fp.x, start);
    for (int i = 0; i < 29; i++) SAY("x%d 0x%lx\n", i, (unsigned long)dump->cpu_gprs[i].x);
    save();
}

void __attribute__((noreturn)) asobi_give_up(const char *why);

static void __attribute__((noreturn)) give_up(const char *who, Result result) {
    if (first()) {
        // Written before the memory is counted: that waits for a lock, which this thread may hold.
        SAY("Asobiyomi " APP_VERSION " gave up: %s, result 0x%x\n", who, (unsigned)result);
        say_callers((u64)__builtin_frame_address(0), program_start());
        save();
        SAY("memory: %zu of %zu MB\n", asobi_heap_used() >> 20, asobi_heap_total() >> 20);
        save();
    }
    svcBreak(BreakReason_Panic, (uintptr_t)&result, sizeof(result));
    for (;;) svcSleepThread(1000000000);
}

// libnx's own is weak, so this one is used.
void __attribute__((noreturn)) diagAbortWithResult(Result result) { give_up("libnx or deko3d", result); }

void __attribute__((noreturn)) asobi_give_up(const char *why) { give_up(why, 0); }

void __attribute__((noreturn)) __wrap_abort(void) { give_up("abort", 0); }
