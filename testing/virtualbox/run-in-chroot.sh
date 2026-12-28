export HOME=/root USER=root LOGNAME=root PATH=/usr/lib/virtualbox:/usr/bin; V=VBoxManage
$V controlvm t poweroff 2>/dev/null; $V unregistervm t --delete 2>/dev/null
$V createvm --name t --ostype Linux_64 --register >/dev/null
$V modifyvm t --memory 1024 --cpus 1 --graphicscontroller vmsvga --vram 128 --accelerate-3d off --audio-enabled off --nic1 none --uart1 0x3F8 4 --uart-mode1 file /w/serial.txt --boot1 dvd --paravirt-provider none
$V storagectl t --name ide --add ide; $V storageattach t --storagectl ide --port 0 --device 0 --type dvddrive --medium /w/t.iso
$V setextradata t VBoxInternal/HM/FallbackToIEM 1
$V setextradata t VBoxInternal/TM/WarpDrivePercentage 35; $V setextradata t VBoxInternal/TM/TSCMode VirtTSCEmulated
: > /w/serial.txt; VBoxHeadless --startvm t > /w/headless.txt 2>&1 < /dev/null &
disown; sleep 6; cat /w/headless.txt
