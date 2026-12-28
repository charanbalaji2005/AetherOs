// SPDX-License-Identifier: GPL-3.0-or-later
// Makes the desktop follow the size of the VirtualBox window, and fill the screen in full-screen mode.
//
// VirtualBox tells the kernel's vboxguest driver which size its window has. The kernel's graphics driver
// (vmwgfx, for the "VMSVGA" controller) has to be told by a program, which is this one. The desktop then
// changes to the new size. With the "VBoxSVGA" controller the kernel driver does it alone, and only needs
// to have the "graphics" capability reported.
//
// VirtualBox gives each size once, and on a slow computer it may come before the graphics driver has
// started. So the last size is kept until the driver took it and the desktop shows it.
// Everything reported here is also written to VirtualBox's own log (VBox.log on the host).
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>
#include <drm/drm.h>
#include <drm/drm_mode.h>
#include <drm/vmwgfx_drm.h>
#include <linux/vbox_err.h>
#include <linux/vboxguest.h>

#define UPDATE_LAYOUT DRM_IOW(DRM_COMMAND_BASE + DRM_VMW_UPDATE_LAYOUT, struct drm_vmw_update_layout_arg)
enum { MAX_SCREENS = 8, EVENT_DISPLAY_CHANGE = 1 << 2, CAP_GRAPHICS = 1 << 2 };
enum { SCREEN_DISABLED = 2, SCREEN_CX = 8, SCREEN_CY = 16 };
enum { CHECK_MS = 2000, CHECKS = 15 };

// VMMDevDisplayDef and VMMDevDisplayChangeRequestMulti in VirtualBox's VMMDev.h.
struct screen { uint32_t flags, id; int32_t x, y; uint32_t cx, cy, bpp; };
struct change_request { struct vbg_ioctl_hdr hdr; uint32_t event_ack, count; struct screen screens[MAX_SCREENS]; };
_Static_assert(sizeof(struct screen) == 28, "size of a screen");
_Static_assert(sizeof(struct change_request) == 24 + 8 + 28 * MAX_SCREENS, "size of the request");

static int vbox;
static struct drm_vmw_rect want[MAX_SCREENS];  // the last size VirtualBox gave
static uint32_t wanted;

static void header(struct vbg_ioctl_hdr *h, uint32_t in, uint32_t out, uint32_t type) {
    *h = (struct vbg_ioctl_hdr){ .size_in = in, .version = VBG_IOCTL_HDR_VERSION, .type = type, .rc = VERR_INTERNAL_ERROR, .size_out = out };
}

__attribute__((format(printf, 1, 2))) static void say(const char *format, ...) {
    static char last[200]; char text[200]; va_list l;
    va_start(l, format); vsnprintf(text, sizeof text, format, l); va_end(l);
    if (!strcmp(text, last)) return;  // the same as before: once is enough
    memcpy(last, text, sizeof last); puts(text); fflush(stdout);
    union { struct vbg_ioctl_log log; char room[sizeof(struct vbg_ioctl_hdr) + 240]; } u;
    int n = snprintf(u.room + sizeof(struct vbg_ioctl_hdr), 240, "BlackBox screen: %.100s\n", text);  // the kernel takes 127 letters, and VirtualBox writes at the end of a line
    header(&u.log.hdr, sizeof(struct vbg_ioctl_hdr) + n, sizeof(struct vbg_ioctl_hdr), VBG_IOCTL_HDR_TYPE_DEFAULT);
    ioctl(vbox, VBG_IOCTL_LOG(n), &u);
}

static int report_graphics(void) {
    struct vbg_ioctl_change_filter f = { .u.in.or_mask = EVENT_DISPLAY_CHANGE };
    header(&f.hdr, sizeof f, sizeof f.hdr, VBG_IOCTL_HDR_TYPE_DEFAULT);
    if (ioctl(vbox, VBG_IOCTL_CHANGE_FILTER_MASK, &f) || f.hdr.rc < 0) return -1;
    struct vbg_ioctl_acquire_guest_caps c = { .u.in = { .flags = 0, .or_mask = CAP_GRAPHICS } };
    header(&c.hdr, sizeof c, sizeof c.hdr, VBG_IOCTL_HDR_TYPE_DEFAULT);
    return ioctl(vbox, VBG_IOCTL_ACQUIRE_GUEST_CAPABILITIES, &c) || c.hdr.rc < 0 ? -1 : 0;
}

static int wait_for_change(uint32_t ms) {  // 1: the window changed, 0: the time is over, -1: it went wrong
    struct vbg_ioctl_wait_for_events w = { .u.in = { .timeout_ms = ms, .events = EVENT_DISPLAY_CHANGE } };
    header(&w.hdr, sizeof w, sizeof w.hdr + sizeof w.u.out, VBG_IOCTL_HDR_TYPE_DEFAULT);
    if (!ioctl(vbox, VBG_IOCTL_WAIT_FOR_EVENTS, &w) && w.hdr.rc >= 0) return 1;
    return errno == EINTR || errno == ETIMEDOUT || w.hdr.rc == VERR_TIMEOUT || w.hdr.rc == VERR_INTERRUPTED ? 0 : -1;
}

static void read_size(uint32_t ack) {  // ask VirtualBox for the size of its window, and keep it
    struct change_request r = { .event_ack = ack, .count = MAX_SCREENS };
    header(&r.hdr, sizeof r, sizeof r, VMMDEVREQ_GET_DISPLAY_CHANGE_REQ_MULTI);
    if (ioctl(vbox, VBG_IOCTL_VMMDEV_REQUEST(sizeof r), &r) || r.hdr.rc < 0) return say("VirtualBox did not give the window's size (%d)", r.hdr.rc);
    uint32_t n = 0; int32_t x = 0;
    for (uint32_t i = 0; i < r.count && i < MAX_SCREENS; i++) {
        struct screen *s = &r.screens[i];
        if (s->flags & SCREEN_DISABLED || !(s->flags & SCREEN_CX) || !(s->flags & SCREEN_CY) || s->cx < 640 || s->cy < 480) continue;
        want[n++] = (struct drm_vmw_rect){ .x = x, .y = 0, .w = s->cx, .h = s->cy }; x += s->cx;
    }
    if (n) { wanted = n; say("the window is %ux%u", want[0].w, want[0].h); }
}

static int graphics_card(void) {  // the first card that vmwgfx drives, or -1
    char path[300]; struct dirent *e; DIR *d = opendir("/dev/dri"); int found = -1;
    while (d && found < 0 && (e = readdir(d))) {
        if (strncmp(e->d_name, "card", 4)) continue;
        snprintf(path, sizeof path, "/dev/dri/%s", e->d_name);
        int fd = open(path, O_RDWR | O_CLOEXEC); if (fd < 0) continue;
        char name[32] = ""; struct drm_version v = { .name = name, .name_len = sizeof name - 1 };
        ioctl(fd, DRM_IOCTL_DROP_MASTER, 0);  // never stand in the desktop's way
        if (!ioctl(fd, DRM_IOCTL_VERSION, &v) && !strcmp(name, "vmwgfx")) found = fd; else close(fd);
    }
    if (d) closedir(d);
    return found;
}

static int shown(int card, uint32_t *w, uint32_t *h) {  // the size of the picture on the first screen
    uint32_t crtcs[MAX_SCREENS]; struct drm_mode_card_res r = { .crtc_id_ptr = (uintptr_t)crtcs, .count_crtcs = MAX_SCREENS };
    if (ioctl(card, DRM_IOCTL_MODE_GETRESOURCES, &r) || !r.count_crtcs) return 0;
    struct drm_mode_crtc c = { .crtc_id = crtcs[0] };
    if (ioctl(card, DRM_IOCTL_MODE_GETCRTC, &c) || !c.mode_valid) return 0;
    *w = c.mode.hdisplay; *h = c.mode.vdisplay;
    return 1;
}

static int apply(void) {  // 1: the screen has the window's size, 0: not yet
    if (!wanted) return 1;
    int card = graphics_card();
    if (card < 0) return say("waiting for the graphics driver"), 0;
    uint32_t w = 0, h = 0; int on = shown(card, &w, &h), fits = on && w == want[0].w && h == want[0].h;
    if (fits) say("the desktop is %ux%u, as the window", w, h);
    else {
        if (on) say("the desktop is %ux%u, the window %ux%u: changing", w, h, want[0].w, want[0].h);
        struct drm_vmw_update_layout_arg a = { .num_outputs = wanted, .rects = (uintptr_t)want };
        if (ioctl(card, UPDATE_LAYOUT, &a)) say("the graphics driver refused %ux%u: %s", want[0].w, want[0].h, strerror(errno));
    }
    close(card);
    return fits;
}

int main(void) {
    if ((vbox = open("/dev/vboxguest", O_RDWR | O_CLOEXEC)) < 0) return perror("/dev/vboxguest"), 1;
    struct vbg_ioctl_driver_version_info v = { .u.in = { .req_version = VBG_IOC_VERSION, .min_version = VBG_IOC_VERSION & 0xffff0000 } };
    header(&v.hdr, sizeof v.hdr + sizeof v.u.in, sizeof v.hdr + sizeof v.u.out, VBG_IOCTL_HDR_TYPE_DEFAULT);
    if (ioctl(vbox, VBG_IOCTL_DRIVER_VERSION_INFO, &v) || v.hdr.rc < 0) return perror("vboxguest version"), 1;
    if (report_graphics()) return perror("vboxguest"), 1;
    read_size(0);
    // Until the desktop has the size: look every 2 seconds, for half a minute after each change; then rest until the
    // next one. While there is no graphics driver or no picture yet, the counting has not begun.
    for (int left = CHECKS, done = apply(); ; ) {
        int e = wait_for_change(done || !left ? UINT32_MAX : CHECK_MS);
        if (e < 0) return perror("Waiting for VirtualBox"), 1;
        if (e) {
            nanosleep(&(struct timespec){ .tv_nsec = 150000000 }, NULL);  // while the window is being dragged, take only some of the steps
            read_size(EVENT_DISPLAY_CHANGE); left = CHECKS;
        }
        int card = graphics_card(); uint32_t w, h;
        if (card >= 0) { if (left && shown(card, &w, &h)) left--; close(card); }
        done = apply();
    }
}
