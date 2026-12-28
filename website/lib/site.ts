/** Every fact the pages repeat lives here. Update this file when you publish a release. */
export const REPO = "https://github.com/charanbalaji2005/BlackBox-Os";
export const REPO_API = "https://api.github.com/repos/charanbalaji2005/BlackBox-Os";

export const RELEASE = {
  name: "BlackBox OS 1.0 Update 4",
  tag: "1.0-update4",
  date: "29 December 2026",
  file: "blackbox-os-1.0-update4-x86_64.iso",
  bytes: 1_490_851_840,
  size: "1.49 GB",
  sha256: "064412040b6a5480960c5a67f8ac7cd041374302bbc9b6d1fe38da57a92b1b9b",
};
export const ISO_URL = `${REPO}/releases/download/${RELEASE.tag}/${RELEASE.file}`;
export const SUM_URL = `${ISO_URL}.sha256`;
export const NOTES_URL = `${REPO}/releases/tag/${RELEASE.tag}`;
export const ISSUES_URL = `${REPO}/issues`;

export type NavLink = { label: string; href: string; note?: string };
export const NAV: (NavLink & { items?: NavLink[] })[] = [
  { label: "Home", href: "/" },
  { label: "Features", href: "/features" },
  { label: "Documentation", href: "/docs", items: [
    { label: "Getting started", href: "/docs/getting-started", note: "Your first hour with the system" },
    { label: "Installation", href: "/install", note: "From ISO to desktop, step by step" },
    { label: "Command reference", href: "/docs/commands", note: "Everything the blackbox tool does" },
    { label: "Hardware", href: "/hardware", note: "What should work, and what is untested" },
    { label: "Performance", href: "/performance", note: "How profiles are chosen" },
    { label: "Security", href: "/security", note: "Protection that is on by default" },
  ] },
  { label: "Packages", href: "/packages" },
  { label: "Developers", href: "/developers", items: [
    { label: "Architecture", href: "/docs/architecture", note: "Services, D-Bus and disk layout" },
    { label: "Build from source", href: "/docs/build-from-source", note: "Compile the whole system" },
    { label: "Package recipes", href: "/docs/package-recipes", note: "One TOML file per package" },
    { label: "Releases", href: "/releases", note: "What is in each version" },
    { label: "Changelog", href: "/changelog", note: "Every fix, with how it was checked" },
    { label: "Roadmap", href: "/roadmap", note: "Done, in progress and planned" },
  ] },
  { label: "Community", href: "/community", items: [
    { label: "Get involved", href: "/community", note: "Test, report, write, package" },
    { label: "Support", href: "/support", note: "Fixes for common problems" },
    { label: "System status", href: "/status", note: "Downloads and repositories" },
    { label: "About", href: "/about", note: "Why this distribution exists" },
  ] },
];

export const FOOTER: { title: string; links: NavLink[] }[] = [
  { title: "Product", links: [{ label: "Download", href: "/download" }, { label: "Features", href: "/features" }, { label: "Releases", href: "/releases" }, { label: "Roadmap", href: "/roadmap" }] },
  { title: "Resources", links: [{ label: "Documentation", href: "/docs" }, { label: "Installation", href: "/install" }, { label: "Packages", href: "/packages" }, { label: "Support", href: "/support" }] },
  { title: "Developers", links: [{ label: "GitHub", href: REPO }, { label: "Architecture", href: "/docs/architecture" }, { label: "Build guide", href: "/docs/build-from-source" }, { label: "Contribute", href: "/docs/contributing" }] },
  { title: "Project", links: [{ label: "About", href: "/about" }, { label: "Community", href: "/community" }, { label: "License", href: `${REPO}/blob/main/LICENSE` }, { label: "Security", href: "/security" }, { label: "Status", href: "/status" }] },
];

export const PAGES: { href: string; title: string; description: string }[] = [
  { href: "/", title: "BlackBox OS", description: "A modern, independent Linux distribution with the GNOME desktop, built from source." },
  { href: "/download", title: "Get BlackBox OS", description: "Download the BlackBox OS 1.0 Update 4 ISO and check it with SHA-256." },
  { href: "/features", title: "Engineered for Performance", description: "The GNOME desktop, the adaptive engine, native packages and recovery." },
  { href: "/install", title: "Your Journey Starts Here", description: "Install BlackBox OS from a USB drive, in a virtual machine or beside Windows." },
  { href: "/docs", title: "BlackBox OS Documentation", description: "Guides and reference for BlackBox OS." },
  { href: "/packages", title: "Explore the Package Repository", description: "Search every package recipe in BlackBox OS." },
  { href: "/hardware", title: "Built for Your Hardware", description: "System requirements, drivers and what has been tested." },
  { href: "/performance", title: "Performance Without Limits", description: "How BlackBox OS chooses a performance profile. Try the rules yourself." },
  { href: "/security", title: "Security by Design", description: "Firewall, AppArmor, disk encryption, signed packages and Secure Boot." },
  { href: "/releases", title: "What's New in BlackBox", description: "Releases of BlackBox OS and what changed in each." },
  { href: "/changelog", title: "Every Improvement Matters", description: "Detailed list of fixes and how each was checked." },
  { href: "/developers", title: "Build With BlackBox", description: "Architecture, build system and developer environments." },
  { href: "/roadmap", title: "The Future of BlackBox", description: "What is done, in progress and planned." },
  { href: "/community", title: "Built Together", description: "Test hardware, report problems and contribute to BlackBox OS." },
  { href: "/support", title: "How Can We Help?", description: "Troubleshooting, common questions and reporting issues." },
  { href: "/about", title: "An Independent Linux Distribution", description: "What BlackBox OS is, and why it is built from source." },
  { href: "/status", title: "BlackBox Infrastructure Status", description: "State of the downloads, source code and package repository." },
];
export const page = (href: string) => PAGES.find((p) => p.href === href)!;
