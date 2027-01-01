// Starts Chromium NX (#156), which has to be a title of its own on the HOME menu: as a program of the Homebrew Menu it has too few addresses.
#include <string.h>
#include <switch.h>

uint64_t asobi_chromium_title(void);
bool asobi_start_title(uint64_t title);

// Sphaira gives a title that it makes the number of this text: the program's path twice, once as the program and once as what it is
// started with. An older number counts too if it is installed.
#define PROGRAM "sdmc:/switch/chromium-nx/chromium-nx.nro"

// 0: it isn't installed, or this is no game's place, from which no other title can be started.
uint64_t asobi_chromium_title(void) {
    AppletType type = appletGetAppletType();
    if (type != AppletType_Application && type != AppletType_SystemApplication) return 0;
    uint64_t hash[SHA256_HASH_SIZE / sizeof(uint64_t)];
    sha256CalculateHash(hash, PROGRAM PROGRAM, strlen(PROGRAM PROGRAM));
    const uint64_t number = hash[0] & 0x00FFFFFFFFFFF000;
    if (R_FAILED(nsInitialize())) return 0;
    uint64_t found = 0;
    static NsApplicationRecord records[64];
    for (s32 from = 0, count = 0; !found && R_SUCCEEDED(nsListApplicationRecord(records, 64, from, &count)) && count > 0; from += count)
        for (s32 i = 0; i < count; i++)
            if (records[i].application_id == (0x0500000000000000 | number) || records[i].application_id == (0x0100000000000000 | number))
                found = records[i].application_id;
    nsExit();
    return found;
}

// At the very end. The system closes this program meanwhile; if it doesn't, the Homebrew Menu comes.
bool asobi_start_title(uint64_t title) {
    if (R_FAILED(appletRequestLaunchApplication(title, NULL))) return false;
    // startup.c asked for time to close. Everything is closed now.
    appletUnlockExit();
    svcSleepThread(10000000000ULL);
    return true;
}
