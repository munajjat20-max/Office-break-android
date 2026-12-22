export const REPO_OWNER = 'munajjat20-max';
export const REPO_NAME = 'Office-break-android';
export const REPO_SLUG = `${REPO_OWNER}/${REPO_NAME}`;

export const GITHUB_REPO_URL = `https://github.com/${REPO_SLUG}`;
export const GITHUB_RELEASES_URL = `${GITHUB_REPO_URL}/releases`;
export const GITHUB_ACTIONS_URL = `${GITHUB_REPO_URL}/actions`;
export const GITHUB_ISSUES_URL = `${GITHUB_REPO_URL}/issues`;

export const API_LATEST_RELEASE_URL = `https://api.github.com/repos/${REPO_SLUG}/releases/latest`;
export const API_RELEASES_URL = `https://api.github.com/repos/${REPO_SLUG}/releases?per_page=100`;

// Downloads of earlier release files that GitHub no longer counts (v3.6.8's APK is gone).
// shortcut: a hand-set floor, raise it if you know the real number.
export const PRIOR_DOWNLOADS = 27;

export const CACHE_STORAGE_KEY = `office_break_release_cache_v1_${REPO_SLUG}`;
export const CACHE_TTL_MS = 60 * 1000; // 1 minute, so new downloads show soon
