#!/usr/bin/env bash
# Try BlackBox OS in a window.  usage: run.sh image.iso [disk.qcow2]
# With a disk, you can install to it; later run it alone:  run.sh "" disk.qcow2
set -euo pipefail
ISO=${1-}; DISK=${2-}; [ -n "$ISO$DISK" ] || { echo "usage: run.sh image.iso [disk.qcow2]" >&2; exit 2; }
command -v qemu-system-x86_64 >/dev/null || { echo "QEMU is not installed (package qemu-system-x86)" >&2; exit 1; }
for c in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd /usr/share/edk2/ovmf/OVMF_CODE.fd /usr/share/edk2/x64/OVMF_CODE.4m.fd; do [ -f "$c" ] && break; done
[ -f "$c" ] || { echo "UEFI firmware for QEMU is not installed (package ovmf or edk2-ovmf)" >&2; exit 1; }
A=(-m 4096 -smp "$(( $(nproc) > 4 ? 4 : $(nproc) ))" -drive "if=pflash,format=raw,readonly=on,file=$c" -device virtio-vga-gl -display gtk,gl=on -device virtio-net-pci,netdev=n -netdev user,id=n -usb -device usb-tablet -audiodev pa,id=a -device intel-hda -device hda-duplex,audiodev=a)
if [ -w /dev/kvm ]; then A+=(-accel kvm -cpu host); else echo "KVM is not available; this will be very slow." >&2; fi
if [ -n "$DISK" ]; then
  [ -f "$DISK" ] || qemu-img create -f qcow2 "$DISK" 40G; A+=(-drive "file=$DISK,if=virtio,discard=unmap")
  [ -f "$DISK.vars" ] || cp "${c/CODE/VARS}" "$DISK.vars"; A+=(-drive "if=pflash,format=raw,file=$DISK.vars")
fi
[ -z "$ISO" ] || A+=(-cdrom "$ISO" -boot d)
exec qemu-system-x86_64 "${A[@]}"
