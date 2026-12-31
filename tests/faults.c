/* Loaded before a program (LD_PRELOAD): the calls that change the file system
   are counted, and the one with the number FAULT_AT fails; with FAULT_FULL set,
   so does every later one that needs room, as on a full disk. The count goes to
   the file FAULT_COUNT at the end; with FAULT_KILL set the program ends there. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>

static long calls;

static int refused(int needs_room) {
    const char *at = getenv("FAULT_AT");
    long n = at ? atol(at) : 0;
    calls++;
    if (n > 0 && (calls == n || (calls > n && needs_room && getenv("FAULT_FULL")))) {
        if (getenv("FAULT_KILL"))
            _exit(99);
        errno = ENOSPC;
        return 1;
    }
    return 0;
}

__attribute__((destructor)) static void tell(void) {
    const char *path = getenv("FAULT_COUNT");
    FILE *f = path ? fopen(path, "w") : NULL;
    if (f) {
        fprintf(f, "%ld\n", calls);
        fclose(f);
    }
}

#define NEXT(name) ((__typeof__(&name))dlsym(RTLD_NEXT, #name))

int mkdir(const char *p, mode_t m) { return refused(1) ? -1 : NEXT(mkdir)(p, m); }
int rename(const char *a, const char *b) { return refused(0) ? -1 : NEXT(rename)(a, b); }
int unlinkat(int d, const char *p, int f) { return refused(0) ? -1 : NEXT(unlinkat)(d, p, f); }
ssize_t write(int fd, const void *p, size_t n) { return fd > 2 && refused(1) ? -1 : NEXT(write)(fd, p, n); }
int open(const char *p, int f, ...) {
    va_list v;
    va_start(v, f);
    mode_t m = f & O_CREAT ? va_arg(v, mode_t) : 0;
    va_end(v);
    return (f & O_CREAT) && refused(1) ? -1 : NEXT(open)(p, f, m);
}
