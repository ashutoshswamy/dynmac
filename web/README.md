# dynmac website

A Next.js app. Needs Node.js 20.9 or later.

```sh
npm install
npm run dev      # http://localhost:3000
npm run build    # production build
npm run lint
```

- `components/`: one file per section. `Island` is the working island at the top, `Still` its pictures.
- `lib/draw.ts` draws the island with the sizes from `src/island.rs`. Change both together.
- `lib/engine.ts` moves it, `lib/store.ts` connects it to the page's buttons, `lib/sample.ts` holds the made-up data.
- `lib/links.ts` holds the site address, which the canonical link, sitemap and robots.txt use.
- `public/settings.png` is `docs/settings.png`, cropped to the window.
