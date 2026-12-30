// What libnx calls when a thread does something the processor refuses, such as reading from address 0: writes crash.txt, which the
// next start tells the user about (crates/asobi-core/src/last_run.rs). Afterwards the console shows its own error screen.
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

void __libnx_exception_handler(ThreadExceptionDump *dump) {
    static bool busy;
    // A crash in here, or of a second thread.
    if (__atomic_exchange_n(&busy, true, __ATOMIC_SEQ_CST)) return;

    MemoryInfo program = {0};
    u32 page;
    svcQueryMemory(&program, &page, (u64)&__libnx_exception_handler);
#define PLACE(address) ((unsigned long)((address) - program.addr))
    SAY("Asobiyomi " APP_VERSION " crashed, reason 0x%x, address 0x%lx\n", (unsigned)dump->error_desc, (unsigned long)dump->far.x);
    SAY("at 0x%lx\nfrom 0x%lx\n", PLACE(dump->pc.x), PLACE(dump->lr.x));
    u64 frame = dump->fp.x;
    for (int i = 0; i < 32 && readable(frame); i++) {
        const u64 *pair = (const u64 *)frame;
        if (pair[1] < program.addr) break;
        SAY("from 0x%lx\n", PLACE(pair[1]));
        if (pair[0] <= frame) break;
        frame = pair[0];
    }
    for (int i = 0; i < 29; i++) SAY("x%d 0x%lx\n", i, (unsigned long)dump->cpu_gprs[i].x);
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
