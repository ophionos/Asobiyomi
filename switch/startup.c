// What libnx calls before and after main: opens the system services that borealis and the core use, and closes them.
// Adapted from borealis's switch_wrapper.c (Apache-2.0, see CREDITS.md). Ours leaves out the fonts in an emulator without a
// console's firmware.
#include <switch.h>

static bool fonts, network;

void userAppInit(void) {
    // The app gets a moment to close properly when the user leaves it.
    appletLockExit();

    SocketInitConfig config = *socketGetDefaultInitConfig();
    AppletType type = appletGetAppletType();
    bool full_memory = type == AppletType_Application || type == AppletType_SystemApplication;
    config.num_bsd_sessions = full_memory ? 12 : 2;
    config.sb_efficiency = full_memory ? 8 : 1;
    network = R_SUCCEEDED(socketInitialize(&config));

    romfsInit();
    // Without firmware, Ryubing says it is system 3.0.0 or so and crashes when it is asked for the fonts. A real console
    // that old only gets our own font instead (chooseFont in app/src/main.cpp).
    fonts = hosversionAtLeast(4, 0, 0) && R_SUCCEEDED(plInitialize(PlServiceType_User));
    setsysInitialize();
    setInitialize();
    psmInitialize();
    nifmInitialize(NifmServiceType_User);
    lblInitialize();
}

void userAppExit(void) {
    lblExit();
    nifmExit();
    psmExit();
    setExit();
    setsysExit();
    if (fonts) plExit();
    romfsExit();
    if (network) socketExit();
    appletUnlockExit();
}
