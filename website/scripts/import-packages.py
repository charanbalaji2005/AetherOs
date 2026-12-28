#!/usr/bin/env python3
"""Refresh data/packages.json from the operating system repository.

    python3 scripts/import-packages.py          (run inside website/)

Needs Python 3.11 or newer. Reads packages/recipes/*.toml and packages/sets/*.txt.
"""
import glob, json, os, re, sys, tomllib

root = sys.argv[1] if len(sys.argv) > 1 else ".."
sets = set()
for f in glob.glob(f"{root}/packages/sets/*.txt"):
    for line in open(f):
        sets.update(line.split("#")[0].split())

RULES = [  # first match wins; tested against the package name
    ("Kernel and boot", r"^(linux|linux-firmware|linux-headers|grub|dracut|plymouth|shim|sbsigntools|efibootmgr|efivar|gnu-efi|kmod|wireless-regdb|fuse3)$"),
    ("BlackBox tools", r"^(aether|blackbox)-"),
    ("Desktop", r"^(gnome-(shell|session|settings-daemon|control-center|desktop|keyring|online-accounts|bluetooth|autoar)|gdm|mutter|xwayland|gvfs|xdg-.*|adwaita-icon-theme|hicolor-icon-theme|sound-theme.*|ibus|tecla|geoclue|localsearch|tinysparql|accountsservice|colord.*|evolution-data-server|gsettings-.*|switcheroo-control|iio-sensor-proxy|dconf|at-spi2-core|startup-notification|desktop-file-utils|shared-mime-info|blueprint-compiler)$"),
    ("Applications", r"^(nautilus|gnome-(console|text-editor|calculator|disk-utility|logs|font-viewer|software)|loupe|baobab|papers|flatpak)$"),
    ("Fonts and text", r"(font|noto|harfbuzz|freetype|pango|fribidi|hunspell|enchant|icu|graphene)"),
    ("Containers", r"^(podman|kubectl|crun|conmon|catatonit|netavark|aardvark-dns|passt|containers-config|ostree|bubblewrap)$"),
    ("Graphics and media", r"^(mesa|vulkan.*|nvidia.*|libdrm|libglvnd|libva|glslang|pipewire|wireplumber|pulseaudio-libs|gst.*|alsa.*|flac|opus|libvorbis|libogg|libsndfile|sbc|libcanberra|gsound|cairo|pixman|gdk-pixbuf|glycin|librsvg|libpng|libjpeg-turbo|libtiff|libwebp|libexif|exempi|exiv2|gexiv2|lcms2|openjpeg|jbig2dec|poppler|ghostscript|qpdf|libdvdread|libepoxy|cups.*|libcups.*|libppd|rtkit)$"),
    ("Networking", r"^(networkmanager.*|openvpn|openssh|curl|iproute2|iputils|dnsmasq|avahi|wpa-supplicant|modemmanager|mobile-broadband.*|bluez|libnl|libndp|libmnl|libnftnl|libnma|nghttp2|libsoup|libpsl|glib-networking|rsync|smbclient-stub|libdaemon|ca-certificates|rest|librest)$"),
    ("Security", r"^(apparmor|nftables|polkit|cryptsetup|gnupg|gnutls|openssl|nss|nspr|nettle|libgcrypt|libassuan|libgpg-error|gpgme|npth|libksba|gcr4?|libsecret|p11-kit|pam|shadow|sudo|libpwquality|cracklib|libseccomp|krb5|keyutils|libxcrypt|libcap.*|libtasn1)$"),
    ("Development", r"^(gcc|binutils|make|cmake|meson|ninja|go|git|lua|perl|python.*|autoconf.*|automake|autotools.*|libtool|m4|flex|bison|gperf|gettext|pkgconf|patch|llvm|vala|gobject-introspection|protobuf|bc|sqlite|gjs|mozjs|duktape|sassc|libsass|xorgproto|xtrans|xcb-proto|wayland-protocols|itstool-stub|glib-bootstrap|libudev-bootstrap|elfutils)$"),
    ("Core system", r"^(glibc.*|bash|coreutils|util-linux|systemd|dbus|grep|sed|gawk|findutils|diffutils|tar|gzip|xz|zstd|bzip2|lz4|cpio|less|nano|file|which-stub|procps|psmisc|kbd|tzdata|hwdata|pciutils|usbutils|e2fsprogs|btrfs-progs|dosfstools|exfatprogs|device-mapper|mandoc|manuals|udisks|upower|power-profiles-daemon|acl.*|attr|ncurses|readline|ncurses|iso-codes|xkeyboard-config)$"),
]
def category(name):
    return next((c for c, r in RULES if re.search(r, name)), "Libraries")

clean = lambda x: re.split(r"[ <>=]", x)[0]
out = []
for f in sorted(glob.glob(f"{root}/packages/recipes/*.toml")):
    d = tomllib.load(open(f, "rb"))
    if d.get("internal"):
        continue  # only used while building, never published
    out.append({
        "n": d["name"], "v": f'{d["version"]}-{d["release"]}', "s": d["summary"], "l": d["license"], "u": d.get("url", ""),
        "c": category(d["name"]), "i": d["name"] in sets, "b": d["build"],
        "d": [clean(x) for x in d.get("depends", [])], "m": [clean(x) for x in d.get("makedepends", [])],
    })
os.makedirs("data", exist_ok=True)
json.dump(out, open("data/packages.json", "w"), ensure_ascii=False, separators=(",", ":"))
from collections import Counter
print(len(out), Counter(p["c"] for p in out), sum(p["i"] for p in out), "in sets", sets - {p["n"] for p in out})
