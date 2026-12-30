/* KWin 6.8 only draws without a graphics card when the kernel has /dev/udmabuf. Virtual PCs often do not: here a piece of shared memory
   stands in for it. Only for the lab (LD_PRELOAD): gcc -shared -fPIC -O2 -o udmabuf.so udmabuf.c -ldl
   SPDX-License-Identifier: GPL-3.0-or-later */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/dma-buf.h>
#include <linux/udmabuf.h>
#include <stdarg.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/syscall.h>
#include <unistd.h>

static int opened(int dir, const char *path, int flags, int mode)
{
    if (path && !strcmp(path, "/dev/udmabuf")) path = "/dev/null";
    return syscall(SYS_openat, dir, path, flags, mode);
}
#define MODE int mode = 0; if (flags & (O_CREAT | __O_TMPFILE)) { va_list a; va_start(a, flags); mode = va_arg(a, int); va_end(a); }
int open(const char *path, int flags, ...) { MODE return opened(AT_FDCWD, path, flags | O_LARGEFILE, mode); }
int open64(const char *path, int flags, ...) { MODE return opened(AT_FDCWD, path, flags | O_LARGEFILE, mode); }

int ioctl(int fd, unsigned long what, ...)
{
    va_list a;
    va_start(a, what);
    void *arg = va_arg(a, void *);
    va_end(a);
    if ((unsigned)what == (unsigned)UDMABUF_CREATE) {
        struct udmabuf_create *c = arg;
        if (c->offset) { errno = EINVAL; return -1; }
        return fcntl(c->memfd, F_DUPFD_CLOEXEC, 3);
    }
    if ((unsigned)what == (unsigned)DMA_BUF_IOCTL_SYNC) return 0;
    return syscall(SYS_ioctl, fd, what, arg);
}
