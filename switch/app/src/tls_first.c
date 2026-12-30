// Zeroes at the very start of every thread's thread-local data. Only the Ryubing emulator needs them: it reads a
// pointer to the thread's name about 0x1A8 bytes in, where official games keep one and homebrew keeps anything. A
// value there that is no address sends the emulator into an endless loop. build.sh links this file first, which puts
// it first (check-nro.py makes sure). It costs 512 bytes per thread.
__attribute__((section(".tdata"), aligned(16))) __thread unsigned long asobi_tls_first[64] = {0};
