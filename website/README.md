# BlackBox OS website

The official website of BlackBox OS: 17 pages, 14 documentation articles, site search and a package browser.

Built with Next.js, TypeScript, Tailwind CSS, Motion, Radix (the base of shadcn/ui) and cmdk. Fonts and images are included, so the site loads nothing from other hosts except the GitHub check on the status page.

## Run it

You need Node.js 20.9 or newer.

```bash
npm install
npm run dev        # http://localhost:3000
npm run build      # writes the finished static site to out/
```

## Put it online

`out/` is plain HTML, CSS and JavaScript. Any static host works.

- **Vercel or Netlify:** import the repository. Vercel needs no settings. On Netlify, the build command is `npm run build` and the publish folder is `out`.
- **GitHub Pages in a project folder:** build with `BASE_PATH=/BlackBox-Os npm run build`, add an empty file named `.nojekyll` to `out/`, then publish `out/`.

Set `SITE_URL` to the final address (for example `https://blackboxos.org`) before you build, so the sitemap and link previews are right.

## Change it

| To change | Edit |
|---|---|
| Release, ISO link, checksum, menus | `lib/site.ts` |
| Documentation | `content/docs/*.md` |
| Homepage | `components/pages/home.tsx` |
| Download and install pages | `components/pages/download.tsx`, `install.tsx` |
| Features, packages, hardware, performance, security | `components/pages/product.tsx` |
| Releases, changelog, developers, roadmap, community, support, about, status | `components/pages/project.tsx` |
| Colours, fonts, buttons | `app/globals.css` |
| Logo | `components/site/logo.tsx`, `app/icon.svg` |
| Package list | `python3 scripts/import-packages.py` |

After each release, update `RELEASE` in `lib/site.ts` first. The download page, checksum checker and install commands all use it.

## Good to know

- The profile simulator repeats the rules in `../blackbox/core/src/profile.rs`. If you change them there, change `lib/profile.ts` too.
- The terminal is a demo with an example computer. Its text follows `../blackbox/cli/src/main.rs`.
- The mountain picture was drawn by a program for this site. It is original.
- `npm run preview:build` makes a small one-page copy of the site in `preview/dist/`.
