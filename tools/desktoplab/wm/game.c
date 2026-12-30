/* A pretend game for the window manager's measurements: a full screen Wayland window that shows RATE pictures per second for SECONDS (0: one for
   every picture of the monitor). "small": only a few pixels change, so that the window manager's own work is seen and not the drawing in software.
   Prints how many pictures it gave, how many were shown and how long one took from the game to the monitor (presentation-time).
   "card": like a real game, its pictures are memory of the graphics card (here pretended, udmabuf.c), so that they can go to the monitor directly.
   "idle": no game, an ordinary window in the middle that does nothing.
   game RATE SECONDS [small|full|card|idle]            SPDX-License-Identifier: GPL-3.0-or-later */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include "linux-dmabuf-v1.h"
#include "pointer-constraints-unstable-v1.h"
#include "presentation-time.h"
#include "relative-pointer-unstable-v1.h"
#include "xdg-shell.h"

static struct wl_compositor *comp;
static struct wl_shm *shm;
static struct xdg_wm_base *wm;
static struct wp_presentation *pres;
static struct zwp_linux_dmabuf_v1 *dma;
static struct wl_surface *surf;
static struct wl_seat *seat;
static struct zwp_pointer_constraints_v1 *hold;
static struct zwp_relative_pointer_manager_v1 *rel;
static long moves;
static int W, H;
static bool ready, room = true;
static long given, shown;
static double *late;
static struct { struct wl_buffer *b; unsigned *px; bool busy; } buf[4];

// the mouse belongs to the game, as in every shooter
static void moved(void *d, struct zwp_relative_pointer_v1 *p, unsigned a, unsigned b, wl_fixed_t x, wl_fixed_t y, wl_fixed_t u, wl_fixed_t v) { moves++; }
static const struct zwp_relative_pointer_v1_listener ml = {moved};
static void can(void *d, struct wl_seat *s, unsigned what)
{
    static struct wl_pointer *p;
    if (p || !(what & WL_SEAT_CAPABILITY_POINTER) || !hold || !rel) return;
    p = wl_seat_get_pointer(s);
    zwp_relative_pointer_v1_add_listener(zwp_relative_pointer_manager_v1_get_relative_pointer(rel, p), &ml, 0);
    zwp_pointer_constraints_v1_lock_pointer(hold, surf, p, 0, ZWP_POINTER_CONSTRAINTS_V1_LIFETIME_PERSISTENT);
}
static const struct wl_seat_listener sl = {can};

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }
static void ping(void *d, struct xdg_wm_base *w, unsigned s) { xdg_wm_base_pong(w, s); }
static const struct xdg_wm_base_listener wml = {ping};
static void reg(void *d, struct wl_registry *r, unsigned n, const char *i, unsigned v)
{
    if (!strcmp(i, "wl_compositor")) comp = wl_registry_bind(r, n, &wl_compositor_interface, 4);
    if (!strcmp(i, "wl_shm")) shm = wl_registry_bind(r, n, &wl_shm_interface, 1);
    if (!strcmp(i, "xdg_wm_base")) { wm = wl_registry_bind(r, n, &xdg_wm_base_interface, 1); xdg_wm_base_add_listener(wm, &wml, 0); }
    if (!strcmp(i, "wl_seat")) seat = wl_registry_bind(r, n, &wl_seat_interface, 1);
    if (!strcmp(i, "zwp_pointer_constraints_v1")) hold = wl_registry_bind(r, n, &zwp_pointer_constraints_v1_interface, 1);
    if (!strcmp(i, "zwp_relative_pointer_manager_v1")) rel = wl_registry_bind(r, n, &zwp_relative_pointer_manager_v1_interface, 1);
    if (!strcmp(i, "zwp_linux_dmabuf_v1")) dma = wl_registry_bind(r, n, &zwp_linux_dmabuf_v1_interface, 3);
    if (!strcmp(i, "wp_presentation")) pres = wl_registry_bind(r, n, &wp_presentation_interface, 1);
}
static void gone(void *d, struct wl_registry *r, unsigned n) {}
static const struct wl_registry_listener rl = {reg, gone};
static void size(void *d, struct xdg_toplevel *t, int w, int h, struct wl_array *s) { if (w > 0) { W = w; H = h; } }
static void bye(void *d, struct xdg_toplevel *t) { exit(0); }
static const struct xdg_toplevel_listener tl = {size, bye};
static void conf(void *d, struct xdg_surface *x, unsigned s) { xdg_surface_ack_configure(x, s); ready = true; }
static const struct xdg_surface_listener xl = {conf};
static void freed(void *d, struct wl_buffer *b) { *(bool *)d = false; }
static const struct wl_buffer_listener bl = {freed};
static void next(void *d, struct wl_callback *c, unsigned t) { wl_callback_destroy(c); room = true; }
static const struct wl_callback_listener cl = {next};
static void out(void *d, struct wp_presentation_feedback *f, struct wl_output *o) {}
static void seen(void *d, struct wp_presentation_feedback *f, unsigned hi, unsigned lo, unsigned ns, unsigned r, unsigned a, unsigned b, unsigned fl)
{
    double *t = d;
    late[shown++] = ((((unsigned long long)hi << 32) | lo) + ns / 1e9 - *t) * 1000;
    free(t);
}
static void never(void *d, struct wp_presentation_feedback *f) { free(d); }
static const struct wp_presentation_feedback_listener fl = {out, seen, never};
static int cmp(const void *a, const void *b) { double x = *(double *)a - *(double *)b; return x < 0 ? -1 : x > 0; }

int main(int n, char **a)
{
    double rate = atof(a[1]), secs = atof(a[2]);
    bool full = n > 3 && !strcmp(a[3], "full");
    bool card = n > 3 && !strcmp(a[3], "card"), idle = n > 3 && !strcmp(a[3], "idle");
    struct wl_display *d = wl_display_connect(0);
    if (!d) return 1;
    wl_registry_add_listener(wl_display_get_registry(d), &rl, 0);
    wl_display_roundtrip(d);
    surf = wl_compositor_create_surface(comp);
    struct xdg_surface *xs = xdg_wm_base_get_xdg_surface(wm, surf);
    xdg_surface_add_listener(xs, &xl, 0);
    struct xdg_toplevel *t = xdg_surface_get_toplevel(xs);
    xdg_toplevel_add_listener(t, &tl, 0);
    xdg_toplevel_set_app_id(t, idle ? "other" : "steam_app_1");
    if (idle) W = 900, H = 600; else xdg_toplevel_set_fullscreen(t, 0);
    wl_surface_commit(surf);
    while (!ready || !W) if (wl_display_dispatch(d) < 0) return 1;
    size_t one = (size_t)W * H * 4;
    // a memory of its own for each picture, as a real driver does it
    for (int i = 0; i < 4; i++) {
        int fd = memfd_create("game", MFD_CLOEXEC | MFD_ALLOW_SEALING);
        if (ftruncate(fd, one) || fcntl(fd, F_ADD_SEALS, F_SEAL_SHRINK)) return 1;
        buf[i].px = mmap(0, one, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
        memset(buf[i].px, 0x20, one);
        if (card) {
            struct zwp_linux_buffer_params_v1 *q = zwp_linux_dmabuf_v1_create_params(dma);
            zwp_linux_buffer_params_v1_add(q, fd, 0, 0, W * 4, 0, 0);
            buf[i].b = zwp_linux_buffer_params_v1_create_immed(q, W, H, 0x34325258, 0);   // XR24, no tiling
        } else {
            struct wl_shm_pool *p = wl_shm_create_pool(shm, fd, one);
            buf[i].b = wl_shm_pool_create_buffer(p, 0, W, H, W * 4, WL_SHM_FORMAT_XRGB8888);
        }
        wl_buffer_add_listener(buf[i].b, &bl, &buf[i].busy);
    }
    struct wl_region *all = wl_compositor_create_region(comp);
    wl_region_add(all, 0, 0, W, H);
    wl_surface_set_opaque_region(surf, all);
    if (seat && !idle) wl_seat_add_listener(seat, &sl, 0);
    late = calloc((size_t)(secs * 20000), sizeof *late);
    if (idle) {
        wl_surface_attach(surf, buf[0].b, 0, 0);
        wl_surface_damage_buffer(surf, 0, 0, W, H);
        wl_surface_commit(surf);
        while (wl_display_dispatch(d) >= 0) {}
        return 0;
    }
    double start = now(), due = start;
    while (now() - start < secs) {
        double left = rate > 0 ? due - now() : room ? 0 : 1;
        int free_one = -1;
        for (int i = 0; i < 4; i++) if (!buf[i].busy) free_one = i;
        if (left <= 0 && free_one >= 0) {
            int i = free_one;
            for (int y = 0; y < 8; y++) for (int x = 0; x < 8; x++) buf[i].px[y * W + x] = given * 2654435761u;
            wl_surface_attach(surf, buf[i].b, 0, 0);
            if (full) wl_surface_damage_buffer(surf, 0, 0, W, H); else wl_surface_damage_buffer(surf, 0, 0, 8, 8);
            if (rate <= 0) { room = false; wl_callback_add_listener(wl_surface_frame(surf), &cl, 0); }
            double *w = malloc(sizeof *w);
            *w = now();
            wp_presentation_feedback_add_listener(wp_presentation_feedback(pres, surf), &fl, w);
            wl_surface_commit(surf);
            buf[i].busy = true;
            given++;
            due += rate > 0 ? 1 / rate : 0;
            if (rate > 0 && due < now() - 0.1) due = now();
        }
        while (wl_display_prepare_read(d)) wl_display_dispatch_pending(d);
        wl_display_flush(d);
        struct pollfd q = {wl_display_get_fd(d), POLLIN, 0};
        left = rate > 0 && free_one >= 0 ? due - now() : 0.1;
        struct timespec ts = {0, left > 0 ? (long)(left * 1e9) : 0};
        if (ppoll(&q, 1, &ts, 0) > 0) wl_display_read_events(d); else wl_display_cancel_read(d);
        if (wl_display_dispatch_pending(d) < 0) { perror("wayland"); return 1; }
    }
    double s = now() - start;
    qsort(late, shown, sizeof *late, cmp);
    printf("{\"given\":%.1f,\"shown\":%.1f,\"mouse\":%.0f,\"late_ms\":[%.2f,%.2f,%.2f]}\n", given / s, shown / s, moves / s, shown ? late[shown / 2] : 0, shown ? late[shown * 95 / 100] : 0, shown ? late[shown * 99 / 100] : 0);
}
