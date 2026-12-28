// SPDX-License-Identifier: GPL-3.0-or-later
// Ends with 0 when this computer has a graphics card that can draw in 3D, and with 1 when the processor has to do it,
// as in most virtual machines. Programs start much faster there when they do not look for 3D graphics first.
#include <dirent.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <drm/drm.h>
#include <drm/virtgpu_drm.h>
#include <drm/vmwgfx_drm.h>

int main(void) {
    char path[300]; struct dirent *e; DIR *d = opendir("/dev/dri"); int no3d = 1;
    while (d && no3d && (e = readdir(d))) {
        if (strncmp(e->d_name, "card", 4)) continue;
        snprintf(path, sizeof path, "/dev/dri/%s", e->d_name);
        int fd = open(path, O_RDWR | O_CLOEXEC); if (fd < 0) continue;
        char name[32] = ""; struct drm_version v = { .name = name, .name_len = sizeof name - 1 };
        if (ioctl(fd, DRM_IOCTL_VERSION, &v)) continue;
        if (!strcmp(name, "vmwgfx")) {
            struct drm_vmw_getparam_arg p = { .param = DRM_VMW_PARAM_3D };
            no3d = ioctl(fd, DRM_IOWR(DRM_COMMAND_BASE + DRM_VMW_GET_PARAM, struct drm_vmw_getparam_arg), &p) || !p.value;
        } else if (!strcmp(name, "virtio_gpu")) {
            int has = 0; struct drm_virtgpu_getparam p = { .param = VIRTGPU_PARAM_3D_FEATURES, .value = (uintptr_t)&has };
            no3d = ioctl(fd, DRM_IOCTL_VIRTGPU_GETPARAM, &p) || !has;
        } else {
            const char *flat[] = { "simpledrm", "bochs-drm", "cirrus", "qxl", "vboxvideo", "hyperv_drm", "ast", "mgag200", "vkms", "vgem", "efidrm", "vesadrm", "udl", "gud" };
            no3d = 0; for (unsigned i = 0; i < sizeof flat / sizeof *flat; i++) no3d |= !strcmp(name, flat[i]);
        }
    }
    return no3d;
}
