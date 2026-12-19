# Landing: status and notes

DeviceHUB landing page. Vite + React + plain CSS. Complete for v0.8.1.

## Run
```
npm.cmd install   # npm on Windows PowerShell
npm.cmd run dev
npm.cmd run build
```

## Structure
- `index.html`: SEO meta tags, canonical/OG/Twitter tags, `SoftwareApplication` and `FAQPage` JSON-LD.
- `src/data.js`: all copy and v0.8.1 facts localized into `en`, `uk`, and `ru`, plus 7 relative `./shots/*.png` slots. Facts match `../AGENTS-INFO.md` and the verified `4.16 MB` release binary.
- `src/App.jsx`: floating nav with animated toggle and EN/UA/RU switcher, Hero, Brands/Stats, Problem, Benefits, Tagline word-by-word reveal, How it works, Screenshots gallery with captions and load/error fallback, Proof (specs + 4 architectural proof cards), FAQ accordion, FinalCta, Footer, plus hash routes (`#/privacy`, `#/terms`, and branded 404).
- `src/styles.css`: flat dark tokens, named Tailwind text styles, spacing tokens, nested radii, `prefers-reduced-motion`, and 390px mobile responsive layout.
- `public/shots/`: screenshot assets (`hero.png`, `keyboard.png`, `mouse.png`, `audio.png`, `devices.png`, `tray.png`, `themes.png`) and `public/og.png`.
- `../.github/workflows/deploy-landing.yml`: GitHub Pages build and deploy workflow on push to `main` touching `landing/**` plus `workflow_dispatch`.

## Done
1. All 7 `SHOTS` wired to relative `./shots/*.png` paths (`loading="eager"` + `fetchPriority="high"` on hero, `loading="lazy"` + `decoding="async"` on gallery shots, image error fallback to placeholder, localized captions).
2. `index.html` updated with absolute `og:image`, `og:url`, `canonical`, `twitter:card="summary_large_image"`, `twitter:image`, and relative `./favicon.svg`.
3. Zero `{{placeholders}}` remaining. Real open source facts in hero proof line (`GPL 3.0 · 136 tests · 4.16 MB · Zero telemetry`), 4 verifiable architectural proof cards replacing fake testimonial slots, and honest Armoury Crate / Cost FAQ copy.
4. Verified `FafuckTuf/DeviceHUB` repo, releases, changelog, security, and license links. Updated v0.8.1 stats: `4.16 MB`, `84` native RGB IDs, `80` wireless 2.4 GHz headset IDs, `136` Rust unit tests, `3` languages.
5. Added `SoftwareApplication` and `FAQPage` JSON-LD plus hash routes for `#/privacy`, `#/terms`, and branded `404` with Back to home navigation and footer links.
6. Full `EN` / `UA` / `RU` localization with navbar & mobile language switcher, `navigator.language` auto-detection, `localStorage` persistence, and `document.documentElement.lang` / `document.title` sync.
7. Audited `styles.css` for 390px mobile responsiveness (zero horizontal overflow, `>= 44px` mobile tap targets, balanced 5-card stats grid, hyphen-free English copy except proper name `G-Helper`).
8. Replaced `@phosphor-icons/react` barrel imports with direct `@phosphor-icons/react/dist/csr/<Icon>` subpath imports (61 total modules transformed in `vite build`, ~502ms).
9. Created `.github/workflows/deploy-landing.yml` using `actions/checkout@v4`, `actions/setup-node@v4`, `actions/upload-pages-artifact@v3`, and `actions/deploy-pages@v4`.

## Remaining external steps
- In GitHub repository settings, enable **Pages -> Source: GitHub Actions** so `deploy-landing.yml` publishes to `https://fafucktuf.github.io/DeviceHUB/`.
- Confirm all 7 PNGs in `public/shots/` (including `themes.png`) and `public/og.png` are committed before deploying.
