# Caelestia for Windows — website

This folder is the project's landing page. It is plain static HTML, CSS and a small script, with no framework, no package manager and no build step. Upload the folder to any static host and it works.

The page is written to match the shell itself: it uses the Caelestia default dark palette from [`crates/shell-core/src/palette.rs`](../crates/shell-core/src/palette.rs), the radius scale from [`crates/shell-core/src/tokens.rs`](../crates/shell-core/src/tokens.rs), the shell's bundled wallpaper, the real logo mark and the shell's UI font (Google Sans Flex, subset to WOFF2). All screenshots are real captures of the release build.

## Files

```
site/
├─ index.html                  the whole page (semantic sections, inline SVG icon sprite)
├─ styles.css                  all styles, design tokens as CSS custom properties
├─ app.js                      tabs, copy buttons, mobile menu, scroll spy (no dependencies)
├─ _headers                    Cloudflare Pages headers: CSP, cache rules
├─ tools/prepare_assets.py     rebuilds everything in assets/ from the repository sources
└─ assets/
   ├─ fonts/GoogleSansFlex-subset.woff2   ~29 KB WOFF2, weights 100–1000, Latin + symbols
   ├─ fonts/GoogleSansFlex-LICENSE.txt    SIL Open Font License 1.1
   ├─ shots/*.jpg               12 screenshots copied from docs/screenshots/
   ├─ wallpaper-1920.jpg        bundled wallpaper, 1920×810 hero background
   ├─ wallpaper-960.jpg         smaller hero background for narrow screens
   ├─ og.jpg                    1200×630 social preview card
   ├─ logo.svg                  the shell logo, on-primary colour for lavender badges
   └─ favicon.svg               lavender rounded square with the logo mark
```

## Preview locally

From the repository root, run either:

```bash
python -m http.server 8080 --directory site
# then open http://localhost:8080
```

or, with Node.js:

```bash
npx serve site
```

You can also open `site/index.html` directly from disk. A local server is closer to the deployed site (relative paths, font loading, copy buttons).

## Deploy on Cloudflare Pages

There is no build command to run. Cloudflare only has to serve the `site` folder.

### Option A — connect the GitHub repository (recommended)

Every push to `main` then redeploys the site.

1. In the Cloudflare dashboard open **Workers & Pages → Create → Pages → Connect to Git**.
2. Pick the `Plutonium-Workshop/caelestia4win` repository and the `main` branch.
3. Set the build options:
   - **Framework preset:** `None`
   - **Build command:** leave empty
   - **Build output directory:** `site`
   - **Root directory (advanced):** leave empty (the repository root)
4. Click **Save and Deploy**. The first deploy finishes in a few seconds, without a build step.

These are the same values as the "Pages" settings form. Do not set the output directory to the repository root: that would publish `Cargo.toml`, `crates/` and the rest of the source as web files.

### Option B — direct upload from the command line

```bash
npx wrangler pages deploy site --project-name caelestia4win
```

The first run opens a browser window to log in to Cloudflare. Later runs upload the folder as-is.

### Option C — direct upload from the dashboard

**Workers & Pages → Create → Pages → Direct Upload**, name the project, then drag the `site` folder (or a ZIP of its contents) into the upload box. `index.html` must be at the top level of the upload, so upload the contents of `site`, not the repository.

### After the first deploy

- Open the `*.pages.dev` address and check the page.
- `_headers` is applied automatically by Cloudflare Pages (security headers, CSP and cache TTLs). Nothing to configure.
- Update the social preview in `index.html`: replace the two relative `og:image` / `twitter:image` values (`assets/og.jpg`) with the full `https://…/assets/og.jpg` address of the deployment. Crawlers need an absolute URL. Relative `twitter:image` must be changed in the same place.
- A custom domain can be added under the Pages project → **Custom domains**.

## Editing the page

Everything is in `index.html`, `styles.css` and `app.js`. Common edits:

| What | Where |
|---|---|
| Version number (`v0.1.0`) | `index.html`: hero chip, footer, and the text in **Prebuilt downloads**. The social card draws it too: `build_og()` in `site/tools/prepare_assets.py` |
| Download links | `index.html` section `#download`: step commands, **Source ZIP** and **Releases page** buttons |
| When the first release exists | Add a "Download for Windows" button in the hero (`.hero-cta`) and in **Prebuilt downloads** that points to the release asset; keep the source steps below it |
| Feature cards | `index.html` section `#features`. The grid has six columns on wide screens: `.card wide` spans three and `.card third` spans two. Below 1000 px it has two columns (wide spans both, third spans one); below 640 px, one column |
| Screenshots | Replace files in `docs/screenshots/`, then run `site/tools/prepare_assets.py` (copies them to `site/assets/shots/`). Tab buttons live in `#screenshots`; each button's `aria-controls` matches the id of its `<figure class="shot-panel">` |
| Hotkeys, CLI flags, file paths | Sections `#hotkeys`, `#download` in `index.html`; keep them in sync with the root `README.md` |
| Colours, radii, type | `:root` custom properties at the top of `styles.css` |
| Navigation | `.nav-tabs` in `index.html`; scroll spy reads the same links in `app.js` |

## Rebuilding the assets

`site/assets/` is generated from files that already live in the repository, so nothing is duplicated by hand. To rebuild after changing the wallpaper, logo, fonts or screenshots:

```bash
python -m pip install fonttools brotli pillow
python site/tools/prepare_assets.py
```

The script reads `assets/fonts/GoogleSansFlex.ttf`, `assets/wallpaper.webp`, `assets/caelestia-logo.svg` and `docs/screenshots/*.jpg`, then writes:

- the WOFF2 font subset (keeps the weight axis, pins optical size, width, grade, roundness and slant at their defaults);
- two JPEG sizes of the wallpaper;
- `logo.svg` and `favicon.svg` rebuilt from the logo paths;
- the `og.jpg` social card (wallpaper, title and tagline drawn with Pillow);
- copies of the 12 screenshots.

If you add text that uses a non-ASCII character, add its code point to `UNICODES` in `prepare_assets.py` and rebuild the font. Otherwise the browser falls back to a system font for that character.

## How the page is put together

- **Top bar** — a fixed floating pill that mirrors the shell's Dashboard tab strip: translucent dark surface, active item filled in the primary lavender. It becomes a menu button under 1080 px.
- **Hero** — bundled wallpaper under a dark gradient scrim, headline, two calls to action, the real desktop capture and a stat strip with the numbers from the README's measured performance section.
- **Features** (`#features`) — eight islands in a six-column grid. The Launcher and Dashboard cards include small non-interactive demos of the launcher input (`=12*7` → `84`) and the Dashboard tab strip.
- **Screenshots** (`#screenshots`) — twelve tabs following the WAI-ARIA tabs pattern. Click, or use Left/Right/Home/End when a tab has focus. Only the active panel is shown, the others stay `hidden`; neighbouring images are marked eager when a tab is selected.
- **Hotkeys** (`#hotkeys`) — the hotkey table from the README as key chips, with the emergency exit called out.
- **Download & install** (`#download`) — numbered build steps with copy buttons, the honest state of prebuilt releases, requirements, the CLI table and the data-file paths.
- **Honest notes** (`#notes`) — taskbar safety, recovery and the native sign-in boundary, plus the known limits.
- **Documentation** (`#docs`) and **footer** — links to the README, `docs/architecture.md`, this guide and the license.

### No React, no bundler

A static page with about 1,250 lines of CSS and 200 lines of JavaScript is faster to load and easier to host than a React build, and it keeps the site to zero dependencies and zero build minutes on Cloudflare. If the project later needs routing or data fetching, Vite + React can be added next to this folder; the existing `styles.css` tokens can be reused as they are.

### Accessibility and privacy

- Semantic landmarks, one `h1`, a skip link, visible `:focus-visible` outlines and `prefers-reduced-motion` support.
- Text contrast uses the shell palette's dark-scheme pairs (`on-surface` on `surface`, `on-primary` on `primary`).
- No cookies, analytics, external fonts or third-party scripts. The only external requests are the links you click.
- `_headers` sets a strict Content Security Policy (`default-src 'self'`) and the usual hardening headers. If you add an external image or embed later, extend `img-src` in `_headers` at the same time.

## Screenshot credits

All screenshots in `site/assets/shots/` are captures of Caelestia for Windows 0.1.0 on Windows 11 at 2560×1440, scaled to 1440×810 JPEG. They show the Dracula colour scheme, which was active during the capture session; the Caelestia default scheme (`#c2c1ff` primary) gives the same layout with a different accent. The screenshots in `docs/screenshots/final/` are the five 1000-px versions used for release checks.
