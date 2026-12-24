// Keeps the rehearsal's throwaway copy small: zeros written where there are zeros already are not stored.
// (The copy holds only the file system's own tables; all file contents are holes, so moving them moves zeros.)
// SPDX-License-Identifier: GPL-3.0-or-later
#define _GNU_SOURCE
#include <dlfcn.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <unistd.h>

static int zeros(const char *b, size_t n) { return !n || (!b[0] && !memcmp(b, b + 1, n - 1)); }

// true: n zero bytes at this place of a file are there already
static int there(int fd, const void *b, size_t n, off64_t at) {
	static char old[1 << 20];
	return n <= sizeof old && zeros(b, n) && pread64(fd, old, n, at) == (ssize_t)n && zeros(old, n);
}

ssize_t pwrite64(int fd, const void *b, size_t n, off64_t at) {
	static ssize_t (*real)(int, const void *, size_t, off64_t);
	if (!real) real = dlsym(RTLD_NEXT, "pwrite64");
	return there(fd, b, n, at) ? (ssize_t)n : real(fd, b, n, at);
}
ssize_t pwrite(int fd, const void *b, size_t n, off_t at) { return pwrite64(fd, b, n, at); }

// ntfsresize moves file contents with lseek and write
ssize_t write(int fd, const void *b, size_t n) {
	static ssize_t (*real)(int, const void *, size_t);
	struct stat st;
	off64_t at;
	if (!real) real = dlsym(RTLD_NEXT, "write");
	if (n >= 512 && !fstat(fd, &st) && S_ISREG(st.st_mode) && (at = lseek64(fd, 0, SEEK_CUR)) >= 0 && there(fd, b, n, at))
		return lseek64(fd, n, SEEK_CUR) < 0 ? -1 : (ssize_t)n;
	return real(fd, b, n);
}
