/* SQLite's locks between threads, from libnx: SQLite brings its own only for Unix and Windows. Every kind is a recursive lock,
 * which is allowed and costs nothing that matters. The numbers and the structure are SQLite's public interface (sqlite3.h). */
#include <stdlib.h>
#include <switch.h>

#define CONFIG_MUTEX 10
/* Kinds 0 and 1 are made on request. The others are fixed ones: 2 to 13 today. */
#define FIXED 32

typedef struct {
    int (*init)(void);
    int (*end)(void);
    RMutex *(*alloc)(int);
    void (*free)(RMutex *);
    void (*enter)(RMutex *);
    int (*try)(RMutex *);
    void (*leave)(RMutex *);
    int (*held)(RMutex *);
    int (*not_held)(RMutex *);
} Methods;

extern int sqlite3_config(int, ...);

static RMutex fixed[FIXED];

static int nothing(void) { return 0; }

static RMutex *lock_alloc(int kind) {
    if (kind >= 2) return kind < FIXED ? &fixed[kind] : NULL;
    RMutex *m = malloc(sizeof(*m));
    if (m) rmutexInit(m);
    return m;
}

static void lock_free(RMutex *m) { free(m); }
static void lock_enter(RMutex *m) { rmutexLock(m); }
static int lock_try(RMutex *m) { return rmutexTryLock(m) ? 0 : 5; /* SQLITE_BUSY */ }
static void lock_leave(RMutex *m) { rmutexUnlock(m); }

/* Call before anything else of SQLite's. */
int asobi_sqlite_locks(void) {
    static const Methods methods = {
        nothing, nothing, lock_alloc, lock_free, lock_enter, lock_try, lock_leave, NULL, NULL,
    };
    return sqlite3_config(CONFIG_MUTEX, &methods);
}
