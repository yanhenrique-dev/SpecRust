// Helper de probe E2E: injeta sequência de eventos (ponteiro/teclado) via
// org_kde_kwin_fake_input no KWin Wayland virtual.
//
// Uso: wl_fake_input <ação> [args] ...
//   motion <x> <y>       move o ponteiro em coordenadas lógicas globais
//   down <botão>         pressiona botão (272 = esquerdo, 273 = direito)
//   up <botão>           solta botão
//   key <keysym>         pressiona e solta uma tecla XKB (ex.: 0xff0d Enter,
//                        0xff1b Escape)
//   sleep <ms>           pausa entre eventos
//
// Compilado pelos probes com wayland-scanner + gcc.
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
    struct wl_display *display = wl_display_connect(NULL);
    if (!display) {
        fprintf(stderr, "wl_fake_input: no wayland display\n");
        return 1;
    }
    struct state s = {0};
    struct wl_registry *reg = wl_display_get_registry(display);
    wl_registry_add_listener(reg, &listener, &s);
    wl_display_roundtrip(display);
    if (!s.fake) {
        fprintf(stderr, "wl_fake_input: no org_kde_kwin_fake_input global\n");
        return 2;
    }
    org_kde_kwin_fake_input_authenticate(s.fake, "specrust-probe", "SpecRust region probe");
    wl_display_roundtrip(display);

    int i = 1;
    while (i < argc) {
        const char *action = argv[i++];
        if (strcmp(action, "motion") == 0 && i + 1 < argc) {
            double x = atof(argv[i++]);
            double y = atof(argv[i++]);
            org_kde_kwin_fake_input_pointer_motion_absolute(
                s.fake, wl_fixed_from_double(x), wl_fixed_from_double(y));
            wl_display_flush(display);
        } else if (strcmp(action, "down") == 0 && i < argc) {
            unsigned button = (unsigned)strtoul(argv[i++], NULL, 10);
            org_kde_kwin_fake_input_button(s.fake, button, 1);
            wl_display_flush(display);
        } else if (strcmp(action, "up") == 0 && i < argc) {
            unsigned button = (unsigned)strtoul(argv[i++], NULL, 10);
            org_kde_kwin_fake_input_button(s.fake, button, 0);
            wl_display_flush(display);
        } else if (strcmp(action, "key") == 0 && i < argc) {
            unsigned keysym = (unsigned)strtoul(argv[i++], NULL, 0);
            org_kde_kwin_fake_input_keyboard_keysym(s.fake, keysym, 1);
            wl_display_flush(display);
            usleep(40000);
            org_kde_kwin_fake_input_keyboard_keysym(s.fake, keysym, 0);
            wl_display_flush(display);
        } else if (strcmp(action, "sleep") == 0 && i < argc) {
            long ms = strtol(argv[i++], NULL, 10);
            if (ms > 0) {
                usleep((useconds_t)ms * 1000);
            }
        } else {
            fprintf(stderr, "wl_fake_input: ação inválida '%s'\n", action);
            return 3;
        }
    }
    wl_display_roundtrip(display);
    wl_display_flush(display);
    usleep(80000);
    return 0;
}
