// Helper de probe (F8.6): injeta um clique via org_kde_kwin_fake_input para
// satisfazer o diálogo interativo de queryWindowInfo do KWin em sessão virtual.
// Compilado por scripts/qa/kwin_live_probe.sh com wayland-scanner + gcc.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <wayland-client.h>
#include "fake-input-client-protocol.h"

struct state {
    struct org_kde_kwin_fake_input *fake;
};

static void global(void *data, struct wl_registry *reg, uint32_t name,
                   const char *iface, uint32_t version)
{
    struct state *s = data;
    if (strcmp(iface, org_kde_kwin_fake_input_interface.name) == 0) {
        s->fake = wl_registry_bind(reg, name, &org_kde_kwin_fake_input_interface,
                                   version < 6 ? version : 6);
    }
}

static void global_remove(void *data, struct wl_registry *reg, uint32_t name)
{
    (void)data;
    (void)reg;
    (void)name;
}

static const struct wl_registry_listener listener = {global, global_remove};

int main(int argc, char **argv)
{
    double x = argc > 1 ? atof(argv[1]) : 100;
    double y = argc > 2 ? atof(argv[2]) : 100;
    struct wl_display *display = wl_display_connect(NULL);
    if (!display) {
        fprintf(stderr, "wl_fake_click: no wayland display\n");
        return 1;
    }
    struct state s = {0};
    struct wl_registry *reg = wl_display_get_registry(display);
    wl_registry_add_listener(reg, &listener, &s);
    wl_display_roundtrip(display);
    if (!s.fake) {
        fprintf(stderr, "wl_fake_click: no org_kde_kwin_fake_input global\n");
        return 2;
    }
    org_kde_kwin_fake_input_authenticate(s.fake, "spectacle-probe", "KWin live probe");
    wl_display_roundtrip(display);
    org_kde_kwin_fake_input_pointer_motion_absolute(
        s.fake, wl_fixed_from_double(x), wl_fixed_from_double(y));
    org_kde_kwin_fake_input_button(s.fake, 272, 1);
    wl_display_flush(display);
    usleep(60000);
    org_kde_kwin_fake_input_button(s.fake, 272, 0);
    wl_display_flush(display);
    usleep(60000);
    wl_display_roundtrip(display);
    fprintf(stderr, "wl_fake_click: clicked %.0f,%.0f\n", x, y);
    return 0;
}
