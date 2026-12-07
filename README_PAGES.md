# Office Break — GitHub Pages Static Site

This directory contains a zero-build, mobile-first static landing and APK distribution site for **Office Break** (`munajjat20-max/Office-break-android`), designed to run on **GitHub Pages** using the **GitHub Releases API** as a dynamic backend.

## Directory Layout

```text
├── README_PAGES.md          # GitHub Pages deployment & verification guide
└── docs/                    # Publishable static site root for GitHub Pages
    ├── index.html           # Semantic HTML5 single-page layout
    ├── styles.css           # Dark-mode-first responsive & glassmorphic CSS
    ├── assets/
    │   └── logo.svg         # App icon & favicon
    └── js/
        ├── config.js        # Repository slug, API endpoints, and cache TTL
        ├── githubApi.js     # GitHub Releases API client, sessionStorage cache & fallbacks
        ├── markdown.js      # XSS-safe Markdown renderer for release notes
        └── app.js           # DOM hydration, accordion logic, and mobile nav
```

---

## How to Enable GitHub Pages on `munajjat20-max/Office-break-android`

1. **Copy the `docs/` folder** into the root of the `munajjat20-max/Office-break-android` repository and commit/push it to your default branch (e.g., `main`).
   ```bash
   git add docs README_PAGES.md
   git commit -m "Add GitHub Pages static site for APK distribution"
   git push origin main
   ```
2. Open your repository on GitHub and navigate to **Settings → Pages**.
3. Under **Build and deployment**:
   - **Source:** Select **Deploy from a branch**.
   - **Branch:** Select `main` (or your default branch) and change the folder dropdown from `/ (root)` to **`/docs`**.
   - Click **Save**.
4. Wait ~1–2 minutes for the `pages-build-deployment` workflow to finish. Your site will be live at:
   `https://munajjat20-max.github.io/Office-break-android/`

---

## How Dynamic APK Distribution Works

On page load, `docs/js/githubApi.js` queries GitHub's public unauthenticated REST API:
- `GET https://api.github.com/repos/munajjat20-max/Office-break-android/releases/latest`
- `GET https://api.github.com/repos/munajjat20-max/Office-break-android/releases?per_page=15`

### Extracted Metadata
- **Version tag** (`tag_name`, e.g., `v0.18.1`) and **publish date** (`published_at`).
- **Direct `.apk` download link** (`browser_download_url`), prioritizing `arm64` / `aarch64` / `v8a` assets when multiple `.apk` files are attached.
- **Exact file size in MB** and **download counter** (`download_count`).
- **Release notes** rendered safely from GitHub Flavored Markdown.
- **Previous Versions / Changelog** accordion populated from `/releases`.

### Caching & Rate-Limit Protection
- Successful responses and rate-limit/empty states are cached in `sessionStorage` for **10 minutes** (`600000 ms`) under a repository-scoped key.
- Users can click the **Refresh** button on the Latest Android Build card to bypass the cache and re-query GitHub on demand.

### Graceful Fallback States
If the repository has no published release tag yet (`404`), a release has no `.apk` asset attached, or the client hits GitHub's unauthenticated API rate limit (`403` / `429`), the page never shows a broken download button:
- The primary CTA falls back to `https://github.com/munajjat20-max/Office-break-android/releases`.
- A clear status badge and fallback banner surface direct links to both **Releases** and **GitHub Actions CI** (`https://github.com/munajjat20-max/Office-break-android/actions`).

---

## Local Testing & Preview Verification

Because the site uses ES modules (`<script type="module">`), serve `docs/` over HTTP rather than opening `file://` directly:

```bash
npx --yes serve docs -l 4173
```

Then open `http://localhost:4173` in your browser. You can also inspect simulated states with query parameters:
- **Live GitHub API (default):** `http://localhost:4173/`
- **Simulated Release State:** `http://localhost:4173/?preview=release`
- **Simulated No-Release Fallback:** `http://localhost:4173/?preview=no-releases`
- **Simulated Rate-Limit Fallback:** `http://localhost:4173/?preview=rate-limited`
