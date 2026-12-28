@echo off
setlocal EnableExtensions
title BlackBox OS in VirtualBox
set "VB=%ProgramFiles%\Oracle\VirtualBox\VBoxManage.exe"
set "VM=BlackBox OS"
if not exist "%VB%" (echo VirtualBox was not found in "%ProgramFiles%\Oracle\VirtualBox". & pause & exit /b 1)

:menu
cls
echo  BlackBox OS in VirtualBox
echo  =========================
echo.
echo  1  Set up the virtual machine "%VM%": new ISO, better sound, 128 MB graphics memory
echo  2  Make it FAST: let VirtualBox use the processor directly (changes Windows, needs a restart)
echo  3  Undo 2
echo  4  Turn 3D graphics on      5  Turn 3D graphics off
echo  6  Exit
echo.
choice /c 123456 /n /m "Your choice: "
if errorlevel 6 exit /b 0
if errorlevel 5 (call :threed off & goto menu)
if errorlevel 4 (call :threed on & goto menu)
if errorlevel 3 goto undo
if errorlevel 2 goto fast
if errorlevel 1 goto setup

:off
"%VB%" showvminfo "%VM%" --machinereadable | findstr /c:"VMState=\"running\"" /c:"VMState=\"paused\"" >nul && (echo. & echo Shut the virtual machine down first. & pause & exit /b 1)
"%VB%" showvminfo "%VM%" --machinereadable | findstr /c:"VMState=\"saved\"" >nul && (
  echo. & echo The machine is asleep in a saved state. It has to be thrown away, as if its power was cut.
  choice /m "Throw the saved state away"
  if errorlevel 2 exit /b 1
  "%VB%" discardstate "%VM%"
)
exit /b 0

:setup
call :off || goto menu
set "ISO="
for /f "delims=" %%f in ('dir /b /o-d "%~dp0blackbox-os-*.iso" 2^>nul') do if not defined ISO set "ISO=%~dp0%%f"
if not defined ISO (echo Put this file in the folder that has the BlackBox OS ISO. & pause & goto menu)
echo Using "%ISO%"
"%VB%" storageattach "%VM%" --storagectl SATA --port 1 --device 0 --type dvddrive --medium "%ISO%" || (echo The ISO could not be attached. & pause & goto menu)
"%VB%" modifyvm "%VM%" --boot1 dvd --boot2 disk --graphicscontroller vmsvga --vram 128 --audio-controller hda --audio-out on
echo. & echo Done. Start "%VM%" in VirtualBox. & pause & goto menu

:threed
call :off || exit /b 1
"%VB%" modifyvm "%VM%" --accelerate-3d %1 && echo 3D graphics is %1. If the picture has errors, turn it off again here.
pause & exit /b 0

:fast
echo.
echo  Windows keeps the processor's virtualization for itself (Hyper-V), so VirtualBox runs in a
echo  very slow way. This turns Hyper-V off at the next start of Windows.
echo.
echo  While it is off, these do NOT work: WSL 2, Docker Desktop, Windows Sandbox, and
echo  "Memory integrity" in Windows Security, which protects Windows. Choice 3 turns it on again.
echo.
choice /m "Turn it off"
if errorlevel 2 goto menu
powershell -NoProfile -Command "Start-Process cmd -Verb RunAs -Wait -ArgumentList '/c bcdedit /set hypervisorlaunchtype off & pause'"
echo.
echo  Now restart Windows. If VirtualBox still shows a green turtle at the bottom right afterwards, turn
echo  "Memory integrity" off: Windows Security, Device security, Core isolation. Then restart again.
pause & goto menu

:undo
powershell -NoProfile -Command "Start-Process cmd -Verb RunAs -Wait -ArgumentList '/c bcdedit /set hypervisorlaunchtype auto & pause'"
echo Restart Windows. & pause & goto menu
