#!/usr/bin/env bash
# Build a bootable BlackBox OS live and installer image from the signed repository.
#   mkiso.sh [--set base|desktop] [--repo DIR] [--out FILE] [--compression LEVEL]
# Host needs: root, mksquashfs, xorriso, mtools, dosfstools. Everything inside the
# image comes from BlackBox OS packages, including the boot loaders.
set -euo pipefail
TOP=$(cd "$(dirname "$0")/.." && pwd); WORK=${BLACKBOX_WORK:-$TOP/out}; SET=desktop REPO=$WORK/repo OUT= LEVEL=15 EXTRA=
while [ $# -gt 0 ]; do case $1 in --set) SET=$2; shift 2;; --repo) REPO=$2; shift 2;; --out) OUT=$2; shift 2;; --compression) LEVEL=$2; shift 2;; --extra-cmdline) EXTRA=$2; shift 2;; *) echo "unknown option $1" >&2; exit 2;; esac; done
[ "$(id -u)" = 0 ] || { echo "mkiso.sh must run as root" >&2; exit 1; }
for t in mksquashfs xorriso mformat mcopy; do command -v $t >/dev/null || { echo "missing host tool: $t" >&2; exit 1; }; done
VER=$(sed -n 's/^VERSION_ID=//p' "$TOP/configs/root/usr/lib/os-release"); OUT=${OUT:-$WORK/blackbox-os-$VER-x86_64.iso}
PKG=${BLACKBOX_PKG:-$TOP/blackbox/target/release/blackbox-pkg}; R=$WORK/image/$SET/root; I=$WORK/image/$SET/iso; LABEL=BLACKBOX_LIVE
step() { printf '\n==> %s\n' "$*"; }
unmount() { for m in dev/pts dev/shm dev proc sys run; do mountpoint -q "$R/$m" && umount -l "$R/$m" || true; done; }
trap unmount EXIT
unmount; rm -rf "$WORK/image/$SET"; mkdir -p "$R"/{dev,proc,sys,run} "$I"/{LiveOS,boot/grub,EFI/BOOT}
mount --bind /dev "$R/dev"; mount -t proc proc "$R/proc"; mount --rbind /sys "$R/sys"; mount --make-rslave "$R/sys"; mount -t tmpfs tmpfs "$R/run"
inroot() { chroot "$R" /usr/bin/env -i PATH=/usr/bin HOME=/root LC_ALL=C.UTF-8 SYSTEMD_OFFLINE=1 BLACKBOX_IMAGE_BUILD=1 "$@"; }

step "Installing packages ($SET)"
# The repository is trusted through the same key and code path as on a user's machine.
mkdir -p "$R/etc/blackbox/repositories.d" "$R/usr/share/blackbox/keys"; cp "$TOP/packages/files/blackbox.pub" "$R/usr/share/blackbox/keys/build.pub"
printf 'name = "build"\nurl = "file://%s"\nkey = "/usr/share/blackbox/keys/build.pub"\n' "$(realpath "$REPO")" > "$R/etc/blackbox/repositories.d/00-build.toml"
names=$(cat "$TOP/packages/sets/base.txt" $([ "$SET" = base ] || echo "$TOP/packages/sets/$SET.txt" "$TOP/packages/sets/developer.txt") | sed 's/#.*//')
"$PKG" --root "$R" refresh 2>/dev/null
"$PKG" --root "$R" -y install $names 2> >(grep -v '^\[' >&2) | tail -2
rm -f "$R/etc/blackbox/repositories.d/00-build.toml" "$R/usr/share/blackbox/keys/build.pub"; rm -rf "$R"/var/cache/blackbox/*
# The signed package lists come along, so that "bpm search" and "bpm info" work before the first connection.
for r in packages:blackbox packages-extras:blackbox-extras; do [ ! -d "$REPO-online/${r%:*}" ] || { mkdir -p "$R/var/cache/blackbox/metadata/${r#*:}"; cp "$REPO-online/${r%:*}"/index.json{,.sig} "$R/var/cache/blackbox/metadata/${r#*:}/"; }; done

step "Source code"
# The whole project travels with the system: on the ISO in /source, on an installed disk in /usr/share/blackbox/source.
Z="$R/usr/share/blackbox/source/blackbox-os-$VER-source.zip"; mkdir -p "${Z%/*}" "$I/source"; python3 "$TOP/build/source-zip.py" "$Z"; cp "$Z" "$I/source/"

step "Configuring"
inroot systemd-sysusers; inroot systemd-tmpfiles --create --exclude-prefix=/dev --exclude-prefix=/run --exclude-prefix=/proc --exclude-prefix=/sys 2>&1 | grep -v 'Duplicate line' || true
inroot systemctl preset-all 2>/dev/null; inroot systemctl --global preset-all 2>/dev/null
inroot systemctl set-default "$([ "$SET" = base ] && echo multi-user.target || echo graphical.target)" 2>/dev/null
# Second pass: caches whose tools were installed after the files they index.
inroot /bin/bash -ec 'ldconfig; systemd-hwdb update --usr; journalctl --update-catalog >/dev/null
  command -v glib-compile-schemas >/dev/null && glib-compile-schemas --strict /usr/share/glib-2.0/schemas
  command -v gio-querymodules >/dev/null && gio-querymodules /usr/lib/gio/modules
  command -v gdk-pixbuf-query-loaders >/dev/null && gdk-pixbuf-query-loaders --update-cache
  command -v update-mime-database >/dev/null && update-mime-database /usr/share/mime
  command -v update-desktop-database >/dev/null && update-desktop-database -q /usr/share/applications
  command -v gtk4-update-icon-cache >/dev/null && for t in hicolor Adwaita; do [ ! -f /usr/share/icons/$t/index.theme ] || gtk4-update-icon-cache -qtf /usr/share/icons/$t; done
  command -v fc-cache >/dev/null && fc-cache -s; command -v dconf >/dev/null && dconf update; true'
# The store knows Flathub from the start (/etc/flatpak/remotes.d), without a connection.
[ "$SET" = base ] || { inroot flatpak remotes --system | grep -q flathub || { echo "Flathub is not set up" >&2; exit 1; }; }
K=$(ls "$R/usr/lib/modules" | sort -V | tail -1); inroot depmod "$K"
cp -a "$TOP/configs/live/." "$R/"; chown -R 0:0 "$R/etc/blackbox" "$R/etc/xdg" "$R/usr/share/applications/org.blackbox.Installer.desktop" "$R/etc/polkit-1/rules.d/10-blackbox-live.rules"
[ "$SET" != base ] || rm -rf "$R/etc/gdm" "$R/etc/xdg/autostart/org.blackbox.Installer.desktop"
inroot useradd -m -c "Live User" -G wheel -s /bin/bash live; inroot passwd -d live >/dev/null
: > "$R/etc/machine-id"; rm -f "$R"/var/log/*.log "$R"/var/lib/systemd/random-seed
"$PKG" --root "$R" verify | grep -vE '/etc/' | head -5 || true

step "Live initramfs"
# The live system is unpacked while it is read: use every processor core for that, not one.
L=$(ls "$R"/usr/lib/dracut/modules.d/*dmsquash-live/dmsquash-live-root.sh); cp -a "$L" "$WORK/dmsquash.orig"
sed -i 's#mount -n -o ro "$SQUASHED_LOOPDEV" /run/initramfs/squashfs#mount -n -o ro,threads=multi "$SQUASHED_LOOPDEV" /run/initramfs/squashfs || &#' "$L"; grep -q threads=multi "$L"
inroot dracut --force --quiet --no-hostonly --add "dmsquash-live" --add-drivers "squashfs overlay iso9660 sr_mod usb_storage uas loop virtio_scsi" --kver "$K" /run/initramfs.img
cp -a "$WORK/dmsquash.orig" "$L"; cp "$R/run/initramfs.img" "$I/boot/initramfs.img"; cp "$R/usr/lib/modules/$K/vmlinuz" "$I/boot/vmlinuz"

step "Boot loaders"
ARGS="root=live:CDLABEL=$LABEL rd.live.image rd.overlay=1 $EXTRA"
cat > "$I/boot/grub/grub.cfg" <<G
set timeout=5
set default=0
insmod all_video
insmod gfxterm
if loadfont /boot/grub/unicode.pf2; then
  # An old BIOS offers GRUB 640x480 as its "auto". Ask for a full screen instead. UEFI already uses the screen's own size.
  if [ "\$grub_platform" = pc ]; then set gfxmode=1920x1080,1600x900,1440x900,1366x768,1280x800,1280x720,1024x768,auto; else set gfxmode=auto; fi
  terminal_output gfxterm
fi
set menu_color_normal=light-gray/black
set menu_color_highlight=white/blue
set color_normal=light-gray/black
menuentry "Start BlackBox OS (try or install)" --class blackbox { set gfxpayload=keep; linux /boot/vmlinuz $ARGS quiet splash; initrd /boot/initramfs.img; }
menuentry "Start with basic graphics" { linux /boot/vmlinuz $ARGS nomodeset; initrd /boot/initramfs.img; }
menuentry "Show start-up messages" { linux /boot/vmlinuz $ARGS plymouth.enable=0 systemd.show_status=1; initrd /boot/initramfs.img; }
if [ "\$grub_platform" = efi ]; then menuentry "Firmware settings" { fwsetup; }; fi
G
F=$(ls "$R"/usr/share/fonts/adwaita/AdwaitaMono-Regular.ttf "$R"/usr/share/fonts/adwaita/*.ttf 2>/dev/null | head -1 || true)
[ -z "$F" ] || inroot grub-mkfont -s 18 -o /run/unicode.pf2 "${F#$R}" && [ ! -f "$R/run/unicode.pf2" ] || cp "$R/run/unicode.pf2" "$I/boot/grub/"
printf 'search --no-floppy --set=root --label %s\nset prefix=($root)/boot/grub\nconfigfile $prefix/grub.cfg\n' "$LABEL" > "$R/run/early.cfg"
MODS="iso9660 fat part_gpt part_msdos search search_label normal configfile linux echo all_video gfxterm font test loadenv reboot halt minicmd"
inroot grub-mkimage -O x86_64-efi -o /run/BOOTX64.EFI -p /boot/grub -c /run/early.cfg $MODS efi_gop efi_uga efifwsetup
inroot grub-mkimage -O i386-pc-eltorito -o /run/eltorito.img -p /boot/grub -c /run/early.cfg $MODS biosdisk vbe vga
cp "$R/run/eltorito.img" "$I/boot/grub/"; cp "$R/run/BOOTX64.EFI" "$I/EFI/BOOT/"
E=$I/boot/efi.img; truncate -s 8M "$E"; mformat -i "$E" -v BLACKBOXEFI ::; mmd -i "$E" ::/EFI ::/EFI/BOOT; mcopy -i "$E" "$R/run/BOOTX64.EFI" ::/EFI/BOOT/
HYBRID=$R/usr/lib/grub/i386-pc/boot_hybrid.img

step "Compressing the system"
unmount; rm -rf "$R/build" "$R/seed"
"$PKG" --root "$R" list > "$I/packages.txt"; mksquashfs "$R" "$I/LiveOS/squashfs.img" -comp zstd -Xcompression-level "$LEVEL" -b 1M -noappend -quiet -no-progress -e boot/grub
step "Writing $OUT"
xorriso -as mkisofs -quiet -iso-level 3 -full-iso9660-filenames -joliet -rational-rock -volid "$LABEL" -partition_offset 16 \
  -b boot/grub/eltorito.img -no-emul-boot -boot-load-size 4 -boot-info-table --grub2-boot-info $([ -f "$HYBRID" ] && echo --grub2-mbr "$HYBRID") \
  -eltorito-alt-boot -e boot/efi.img -no-emul-boot -isohybrid-gpt-basdat -append_partition 2 0xef "$E" -o "$OUT" "$I"
(cd "$(dirname "$OUT")" && sha256sum "$(basename "$OUT")" > "$(basename "$OUT").sha256"); ls -lh "$OUT"
