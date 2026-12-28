"use client";
import Link from "next/link";
import { RELEASE } from "@/lib/site";
import { asset } from "@/lib/utils";
import { NextStep, PageHero, Section } from "../site/parts";
import { Accordion, CodeBlock, Notice, Tabs } from "../ui/basics";
import { Timeline } from "../ui/scroll";

const Shot = ({ f, alt }: { f: string; alt: string }) => <img src={asset(`/img/screen-${f}.webp`)} alt={alt} loading="lazy" className="shot mt-6 w-full max-w-2xl rounded-lg border border-line" />;

export function InstallPage() {
  return (
    <>
      <PageHero title="Your journey starts here." lead={<p>From ISO to desktop in six steps. You can stop after step four and keep using the live desktop without installing.</p>}>
        <Link href="/download" className="btn btn-solid">Download the ISO</Link><a href="#on-walkthrough" className="btn btn-line bg-void">Go to the steps</a>
      </PageHero>
      <Section tone="paper" title="Before you begin">
        <div className="grid gap-5 md:grid-cols-2">
          <Notice title="Back up your files">BlackBox OS has been tested in virtual machines, not on physical computers. Keep a copy of anything you want to keep.</Notice>
          <Notice title="Have these ready">A 64-bit computer with 4 GB of memory or more, 20 GB of disk space, and a USB drive of 4 GB or more that can be erased.</Notice>
        </div>
      </Section>
      <Section id="on-walkthrough" title="Installation walkthrough">
        <Timeline items={[
          { label: "Step 1", title: "Download the ISO", body: <p>Get <Link href="/download" className="text-white">{RELEASE.name}</Link>. The same file works for USB drives, VMware, VirtualBox and QEMU.</p> },
          { label: "Step 2", title: "Verify the ISO", body: <p>The <Link href="/download" className="text-white">download page</Link> can check the file for you in the browser. It takes under a minute on most computers.</p> },
          { label: "Step 3", title: "Create a bootable USB", body: <Tabs label="Your current system" tabs={[
            { name: "Windows", body: <ol className="list-decimal space-y-2 pl-5"><li>Open Rufus or balenaEtcher.</li><li>Choose the ISO and your USB drive.</li><li>In Rufus, press Start and choose <strong className="text-white">DD image</strong> mode. The other mode does not work.</li></ol> },
            { name: "Linux", body: <><CodeBlock code={`lsblk    # find the USB drive, for example /dev/sdb\nsudo dd if=${RELEASE.file} of=/dev/sdX bs=4M status=progress oflag=sync`} /><p className="mt-3">Check the drive name twice. This erases it.</p></> },
            { name: "macOS", body: <ol className="list-decimal space-y-2 pl-5"><li>Open balenaEtcher.</li><li>Choose the ISO, then the USB drive.</li><li>Press Flash and wait until it has checked the drive.</li></ol> },
          ]} /> },
          { label: "Step 4", title: "Boot BlackBox OS", body: <><p>Turn <strong className="text-white">Secure Boot off</strong> in the firmware settings. Then choose the USB drive in the start-up menu, often F12, F9 or Esc, and pick <em>Start BlackBox OS (try or install)</em>.</p><p className="mt-3">The desktop runs from the drive and changes nothing on the computer. Check Wi-Fi, sound, the touchpad, brightness and suspend.</p><Shot f="desktop" alt="The live desktop with the installer open" /></> },
          { label: "Step 5", title: "Complete installation", body: <><p>The installer asks for language, keyboard, time zone, disk, encryption and your account. <strong className="text-white">Nothing is written until you confirm on the last page.</strong></p>
            <table className="tbl stack mt-5 max-w-3xl"><tbody><tr><td>Erase a disk</td><td>Everything on it is deleted. You confirm a second time, by name.</td></tr><tr><td>Install beside another system</td><td>For UEFI computers with 20 GB or more of unpartitioned space. Existing partitions are not changed.</td></tr><tr><td>Make room beside Windows</td><td>For UEFI computers. The installer makes the Windows partition smaller and keeps its files. Back them up first.</td></tr><tr><td>Btrfs</td><td>Recommended. It allows snapshots.</td></tr><tr><td>Encryption</td><td>LUKS2. A forgotten passphrase cannot be recovered.</td></tr></tbody></table><Shot f="installer-confirm" alt="The installer asking to confirm before it erases a disk" /></> },
          { label: "Step 6", title: "Welcome to BlackBox", body: <><p>Sign in with the account you made. Welcome opens once and offers appearance, performance, applications and developer tools.</p><p className="mt-3"><Link href="/docs/getting-started" className="text-white">Continue with the first hour</Link></p></> },
        ]} />
      </Section>
      <Section tone="paper" split title="Keep Windows" lead={<p>The installer can make the Windows partition smaller for you, or you can make room yourself first.</p>}>
        <ol className="list-decimal space-y-4 pl-6 text-lg marker:font-head marker:font-semibold"><li>Back up your files, turn off Fast Startup and shut Windows down fully.</li><li>Suspend BitLocker, and keep its recovery key somewhere safe.</li><li>In the installer, choose <em>Make room beside Windows</em>. If you already shrank the partition in Windows Disk Management, choose <em>Install beside another system</em>.</li><li>Windows then appears in the start-up menu.</li></ol>
      </Section>
      <Section split title="Common installation problems">
        <Accordion items={[
          { q: "The USB drive does not start", a: <p>Check that Secure Boot is off and that you wrote the drive in DD image mode. Then choose the drive again in the start-up menu.</p> },
          { q: "The screen stays black", a: <p>Restart and choose <em>Start with basic graphics</em> in the start-up menu. In VMware, you can also turn off Accelerate 3D graphics.</p> },
          { q: "The installer does not offer to install beside my system", a: <p>This choice needs a UEFI computer and 20 GB or more of unpartitioned space. Free space inside an existing partition does not count.</p> },
          { q: "No disk is shown in VMware", a: <p>NVMe, SATA and LSI Logic disks all work. Check that the virtual machine has a disk of 20 GB or more.</p> },
          { q: "The start-up menu is missing after installing", a: <p>Choose BlackBox OS in the firmware’s own menu, or start from the USB drive.</p> },
        ]} />
      </Section>
      <NextStep title="Something else?" lead="The support page covers updates, graphics cards and recovery." href="/support" label="Open support" more={{ href: "/docs", label: "Read the documentation" }} />
    </>
  );
}
