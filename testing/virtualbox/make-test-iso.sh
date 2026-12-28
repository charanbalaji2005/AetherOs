set -e; cd /tmp/vbx; R=/home/claude/aetheros/out/image/desktop/root; M=$R/usr/lib/modules/6.18.40-blackbox/kernel/drivers
cp bb/usr/bin/busybox ini/bin/; mkdir -p ini/mods; n=0; for f in gpu/drm/ttm/ttm gpu/drm/drm_ttm_helper gpu/drm/vmwgfx/vmwgfx virt/vboxguest/vboxguest; do n=$((n+1)); [ -e ini/mods/$n-$(basename $f).ko ] || zstd -dqf $M/$f.ko.zst -o ini/mods/$n-$(basename $f).ko; done
gcc -static -O2 -o ini/bin/vbox-display ${SRC:-/home/claude/aetheros/guest/vbox-display.c}
(cd ini && find . | ../bb/usr/bin/cpio -o -H newc --quiet) | gzip -1 > iso/boot/ini.gz
[ -d w0 ] || { mkdir w0; cp $R/usr/bin/grub-mkimage w0/; }
printf 'set timeout=0\nmenuentry t { linux /boot/vmlinuz console=ttyS0 nokaslr mitigations=off no_timer_check audit=0 order=%s\ninitrd /boot/ini.gz\n}\n' ${ORDER:-late} > iso/boot/grub/grub.cfg
chroot $R /usr/bin/grub-mkimage -O i386-pc-eltorito -o /tmp/elt.img -p /boot/grub iso9660 linux normal configfile biosdisk part_msdos; mv $R/tmp/elt.img iso/boot/elt.img
mkdir -p iso/boot/grub/i386-pc; cp $R/usr/lib/grub/i386-pc/*.{mod,lst} iso/boot/grub/i386-pc/
xorriso -as mkisofs -quiet -R -b boot/elt.img -no-emul-boot -boot-load-size 4 -boot-info-table -o r/w/t.iso iso 2>&1 | tail -1; ls -la r/w iso/boot
