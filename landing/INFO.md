# Landing: status and TODO

Skeleton of the DeviceHUB landing page. Vite + React + plain CSS. Committed as WIP because the author's AI limits ran out; to be finished on another account.

## Run
```
npm.cmd install   # npm on Windows PowerShell
npm.cmd run dev
npm.cmd run build
```

## Structure
- `src/data.js`: all copy, facts, FAQ, screenshot slots (`SHOTS`). Facts come from `../AGENTS-INFO.md`.
- `src/App.jsx`: sections (Hero, Brands, Problem, Benefits, Tagline, How, Screens, Proof, FAQ, FinalCta, Footer).
- `src/styles.css`: tokens and named text styles (spacing, radius, colors from the landing-page-design skill).
- `public/shots/`: put screenshots here.

## Done
- All sections above, nav with mobile menu, tagline word by word reveal, FAQ accordion.
- Geist font, Phosphor icons, flat dark backgrounds, hero gradient on text only.
- IntersectionObserver reveals, `prefers-reduced-motion`, skip link, favicon, meta tags.
- Copy is English, no invented stats. `npm run build` passes.

## TODO
1. Screenshots for 7 slots in `SHOTS` (hero, keyboard, mouse, audio, devices, tray, themes): drop files into `public/shots/`, set `src`.
2. `public/og.png` (1200x630), absolute `og:image` and `og:url` after deploy.
3. Replace `{{placeholders}}`: GitHub stars (hero), Armoury Crate wording (FAQ), donate or sponsor link (FAQ), testimonials (Proof, only real ones).
4. Verify repo and releases links in `data.js` (`FafuckTuf/DeviceHUB`).
5. Branded 404, privacy and terms pages, cookie decision, FAQPage JSON-LD.
6. Decide on languages (uk, ru, en like the app).
7. Check at 390px width, check copy for hyphens, add skeleton and error states if a form appears.
8. Replace barrel imports from `@phosphor-icons/react` with direct icon imports (slow dev server, 4574 modules).
9. Deploy (GitHub Pages or Cloudflare Pages); `base` in `vite.config.js` is `./`.
