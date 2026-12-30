/* A pretend mouse that moves RATE times per second for SECONDS (KWin's fake input). mouse RATE SECONDS. SPDX-License-Identifier: GPL-3.0-or-later */
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wayland-client.h>
#include "fake-input.h"
static struct org_kde_kwin_fake_input *f;
static void reg(void *d, struct wl_registry *r, unsigned n, const char *i, unsigned v) { if (!strcmp(i, "org_kde_kwin_fake_input")) f = wl_registry_bind(r, n, &org_kde_kwin_fake_input_interface, 2); }
static void gone(void *d, struct wl_registry *r, unsigned n) {}
static const struct wl_registry_listener rl = {reg, gone};
int main(int n, char **a)
{
    struct wl_display *d = wl_display_connect(0);
    if (!d) return 1;
    wl_registry_add_listener(wl_display_get_registry(d), &rl, 0);
    wl_display_roundtrip(d);
    if (!f) return 2;
    org_kde_kwin_fake_input_authenticate(f, "lab", "pretend mouse");
    long rate = atol(a[1]), all = rate * atol(a[2]);
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    for (long i = 0; i < all; i++) {
        org_kde_kwin_fake_input_pointer_motion(f, wl_fixed_from_int(i / 50 % 2 ? 1 : -1), wl_fixed_from_int(i / 70 % 2 ? 1 : -1));
        if (wl_display_flush(d) < 0) return 3;
        if ((t.tv_nsec += 1000000000 / rate) >= 1000000000) t.tv_nsec -= 1000000000, t.tv_sec++;
        clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &t, 0);
    }
}
