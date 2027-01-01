/* For the files of libarchive that we use, on a PC and on the Switch. What it asks for and isn't here, it does without: among
   others locales, its own encryption, and files of its own (we give it the bytes). */
#define __LIBARCHIVE_CONFIG_H_INCLUDED 1
#define HAVE_CTYPE_H 1
#define HAVE_ERRNO_H 1
#define HAVE_FCNTL_H 1
#define HAVE_INTTYPES_H 1
#define HAVE_LIMITS_H 1
#define HAVE_LZMA_H 1
#define HAVE_STDDEF_H 1
#define HAVE_STDINT_H 1
#define HAVE_STDLIB_H 1
#define HAVE_STRING_H 1
#define HAVE_SYS_STAT_H 1
#define HAVE_SYS_TYPES_H 1
#define HAVE_TIME_H 1
#define HAVE_UNISTD_H 1
#define HAVE_WCHAR_H 1
#define HAVE_WCTYPE_H 1
#define HAVE_STRCHR 1
#define HAVE_STRRCHR 1
#define HAVE_MEMMOVE 1
#define HAVE_MEMSET 1
#define HAVE_STRERROR 1
#define HAVE_WCSCPY 1
#define HAVE_WCSLEN 1
#define HAVE_WMEMCMP 1
#define HAVE_WMEMCPY 1
#define HAVE_WMEMMOVE 1
#define HAVE_WCTOMB 1
#define HAVE_MBRTOWC 1
#define HAVE_WCRTOMB 1
#define HAVE_EILSEQ 1
#define HAVE_INTMAX_T 1
#define HAVE_UINTMAX_T 1
#define HAVE_DECL_INT64_MAX 1
#define HAVE_DECL_INT64_MIN 1
#define HAVE_DECL_UINT64_MAX 1
#define HAVE_DECL_SIZE_MAX 1
#define HAVE_DECL_SSIZE_MAX 1
#define HAVE_DECL_UINT32_MAX 1
#define HAVE_DECL_INT32_MAX 1
#define HAVE_DECL_INT32_MIN 1
#define HAVE_DECL_INTMAX_MAX 1
#define HAVE_DECL_INTMAX_MIN 1
#define HAVE_DECL_UINTMAX_MAX 1
#define SIZEOF_WCHAR_T 4

/* All names become UTF-8, whatever the system is set to. Without iconv it can do that from UTF-16, but not from old Japanese or Chinese sets. */
#define HAVE_NL_LANGINFO 1
#define CODESET 0
#define nl_langinfo(item) "UTF-8"

/* newlib hasn't got it. */
#include <limits.h>
#include <stdint.h>
#ifndef SSIZE_MAX
#define SSIZE_MAX INTPTR_MAX
#endif

/* Files come from strangers, and some ask for more memory than there is. So libarchive gets its memory from limit.c, which says no. */
#include <stdlib.h>
#include <lzma.h>
void *asobi_archive_malloc(size_t size);
void *asobi_archive_calloc(size_t count, size_t size);
void *asobi_archive_realloc(void *old, size_t size);
lzma_ret asobi_archive_lzma(lzma_stream *stream, const lzma_filter *filters);
#define malloc asobi_archive_malloc
#define calloc asobi_archive_calloc
#define realloc asobi_archive_realloc
#define lzma_raw_decoder asobi_archive_lzma
