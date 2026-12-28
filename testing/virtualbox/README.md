# Testing in VirtualBox without processor virtualization

`guest/vbox-display.c` was tested in VirtualBox 7.2.6 itself, on a computer without VT-x and without VirtualBox's kernel driver:
VirtualBox can interpret the processor in software. That is about a hundred times slower, so the test is a tiny system: the BlackBox
kernel, `vmwgfx`, `vboxguest`, the service, and `kms.c`, which stands in for the desktop.

1. Unpack Ubuntu 26.04's `virtualbox` package and the libraries it needs into a folder.
2. Replace its `VBoxHeadless` with `headless.c`, which starts VirtualBox with "driverless" and "interpreter allowed".
3. `make-test-iso.sh` builds the test disc, `run-in-chroot.sh` makes and starts the machine (the clock runs at 35 %).
4. `VBoxManage controlvm t setvideomodehint 1920 955 32` does what dragging the window does.

Result on 28 December 2026: 1920x955, 1920x1080, 1440x900 and 1600x1000 all reached the driver and the screen.
The paths in the scripts are those of the machine they were written on.
