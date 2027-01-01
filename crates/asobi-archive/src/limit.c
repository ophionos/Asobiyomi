/* The memory of libarchive, with a limit for each piece. Its large pieces are the dictionaries, and there are at most two. */
#include <lzma.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

static size_t most = 256u << 20;
/* Whether something was refused, to tell "too much memory" from "damaged". */
static _Thread_local int refused;

void asobi_archive_limit(size_t bytes) { __atomic_store_n(&most, bytes, __ATOMIC_RELAXED); }

int asobi_archive_refused(void)
{
    int was = refused;
    refused = 0;
    return was;
}

static int fits(uint64_t size)
{
    if (size <= __atomic_load_n(&most, __ATOMIC_RELAXED))
        return 1;
    refused = 1;
    return 0;
}

void *asobi_archive_malloc(size_t size) { return fits(size) ? malloc(size) : NULL; }

void *asobi_archive_calloc(size_t count, size_t size)
{
    uint64_t all;
    if (__builtin_mul_overflow((uint64_t)count, (uint64_t)size, &all))
        all = UINT64_MAX;
    return fits(all) ? calloc(count, size) : NULL;
}

void *asobi_archive_realloc(void *old, size_t size) { return fits(size) ? realloc(old, size) : NULL; }

lzma_ret asobi_archive_lzma(lzma_stream *stream, const lzma_filter *filters)
{
    uint64_t needed = lzma_raw_decoder_memusage(filters);
    /* UINT64_MAX: the filters are wrong, and it says so itself. */
    return needed == UINT64_MAX || fits(needed) ? lzma_raw_decoder(stream, filters) : LZMA_MEMLIMIT_ERROR;
}

/* For the names of temporary files, which reading never makes. A linker that keeps unused code still asks for it. */
int archive_random(void *to, size_t size)
{
    (void)to;
    (void)size;
    return -30; /* ARCHIVE_FATAL */
}
