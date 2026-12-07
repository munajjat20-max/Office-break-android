import {
  API_LATEST_RELEASE_URL,
  API_RELEASES_URL,
  CACHE_STORAGE_KEY,
  CACHE_TTL_MS,
  GITHUB_ACTIONS_URL,
  GITHUB_RELEASES_URL,
} from './config.js';

export function formatMegabytes(bytes) {
  if (typeof bytes !== 'number' || !Number.isFinite(bytes) || bytes <= 0) {
    return null;
  }
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function formatDownloadCount(count) {
  if (typeof count !== 'number' || !Number.isFinite(count) || count < 0) {
    return '0';
  }
  return new Intl.NumberFormat('en-US').format(count);
}

export function formatPublishDate(isoDate) {
  if (!isoDate) return 'Date unavailable';
  const parsed = new Date(isoDate);
  if (Number.isNaN(parsed.getTime())) return 'Date unavailable';
  return new Intl.DateTimeFormat('en-US', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  }).format(parsed);
}

export function selectApkAsset(assets = []) {
  if (!Array.isArray(assets)) return null;
  const apkAssets = assets.filter(
    (asset) => asset && typeof asset.name === 'string' && asset.name.toLowerCase().endsWith('.apk')
  );
  if (apkAssets.length === 0) return null;

  const arm64Match = apkAssets.find((asset) =>
    /(arm64|aarch64|v8a)/i.test(asset.name)
  );
  return arm64Match || apkAssets[0];
}

export function normalizeRelease(rawRelease) {
  if (!rawRelease || typeof rawRelease !== 'object') return null;

  const apkAsset = selectApkAsset(rawRelease.assets);
  const apkDownloads = Array.isArray(rawRelease.assets)
    ? rawRelease.assets
        .filter((a) => a && typeof a.name === 'string' && a.name.toLowerCase().endsWith('.apk'))
        .reduce((sum, a) => sum + (Number(a.download_count) || 0), 0)
    : 0;

  return {
    id: rawRelease.id ?? rawRelease.tag_name,
    tagName: rawRelease.tag_name || rawRelease.name || 'Release',
    title: rawRelease.name || rawRelease.tag_name || 'Office Break Release',
    publishedAt: rawRelease.published_at || rawRelease.created_at || null,
    publishedDateFormatted: formatPublishDate(rawRelease.published_at || rawRelease.created_at),
    htmlUrl: rawRelease.html_url || GITHUB_RELEASES_URL,
    body: rawRelease.body || '',
    prerelease: Boolean(rawRelease.prerelease),
    apk: apkAsset
      ? {
          name: apkAsset.name,
          downloadUrl: apkAsset.browser_download_url,
          sizeBytes: apkAsset.size,
          sizeFormatted: formatMegabytes(apkAsset.size),
          downloadCount: apkAsset.download_count ?? apkDownloads,
          downloadCountFormatted: formatDownloadCount(apkAsset.download_count ?? apkDownloads),
        }
      : null,
    totalApkDownloads: apkDownloads,
    totalApkDownloadsFormatted: formatDownloadCount(apkDownloads),
  };
}

function readCache(storage, now = Date.now()) {
  if (!storage) return null;
  try {
    const raw = storage.getItem(CACHE_STORAGE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed.cachedAt !== 'number' || !parsed.data) {
      return null;
    }
    if (now - parsed.cachedAt > CACHE_TTL_MS) {
      storage.removeItem(CACHE_STORAGE_KEY);
      return null;
    }
    return {
      ...parsed.data,
      fromCache: true,
      cachedAt: parsed.cachedAt,
    };
  } catch {
    return null;
  }
}

function writeCache(storage, data, now = Date.now()) {
  if (!storage) return;
  try {
    storage.setItem(
      CACHE_STORAGE_KEY,
      JSON.stringify({
        cachedAt: now,
        data,
      })
    );
  } catch {
    // Ignore storage quota or private browsing restrictions
  }
}

function createFallbackState(reason, message) {
  return {
    status: reason, // 'no-releases' | 'rate-limited' | 'error'
    statusMessage: message,
    latest: null,
    releases: [],
    fallbackReleasesUrl: GITHUB_RELEASES_URL,
    fallbackActionsUrl: GITHUB_ACTIONS_URL,
    fromCache: false,
    cachedAt: Date.now(),
  };
}

export function getPreviewFixture(mode) {
  if (mode === 'no-releases') {
    return {
      ...createFallbackState(
        'no-releases',
        'No formal release tag is published yet. Download directly from GitHub Releases or CI Artifacts.'
      ),
      isPreview: true,
    };
  }

  if (mode === 'rate-limited') {
    return {
      ...createFallbackState(
        'rate-limited',
        'GitHub API rate limit reached for this network. Use the direct GitHub Releases or Actions links below.'
      ),
      isPreview: true,
    };
  }

  if (mode === 'release') {
    const latest = normalizeRelease({
      id: 180100,
      tag_name: 'v0.18.1',
      name: 'Office Break v0.18.1',
      published_at: '2026-11-28T10:15:00Z',
      html_url: `${GITHUB_RELEASES_URL}/tag/v0.18.1`,
      prerelease: false,
      body: [
        '### Highlights',
        '- Improved **wgpu** swapchain stability on Mali and Adreno GPUs.',
        '- Added faster `.xlsx` formula recalculation in **Eclipse Break (GridCraft)**.',
        '- Bundled 55 offline fonts with crisp subpixel glyph caching.',
        '',
        '### Verification',
        '- Zero `INTERNET` permission in `AndroidManifest.xml`.',
        '- Built for `arm64-v8a` (`libofficebreak_native.so`).',
      ].join('\n'),
      assets: [
        {
          name: 'office-break-v0.18.1-arm64-v8a.apk',
          browser_download_url: `${GITHUB_RELEASES_URL}/download/v0.18.1/office-break-v0.18.1-arm64-v8a.apk`,
          size: 24_851_251,
          download_count: 1428,
        },
      ],
    });

    const older = normalizeRelease({
      id: 180000,
      tag_name: 'v0.18.0',
      name: 'Office Break v0.18.0',
      published_at: '2026-11-12T16:40:00Z',
      html_url: `${GITHUB_RELEASES_URL}/tag/v0.18.0`,
      prerelease: false,
      body: [
        '- Introduced **Slide Break (DeckCraft)** presenter view.',
        '- Added optional automatic backup folder copy on save.',
      ].join('\n'),
      assets: [
        {
          name: 'office-break-v0.18.0-arm64-v8a.apk',
          browser_download_url: `${GITHUB_RELEASES_URL}/download/v0.18.0/office-break-v0.18.0-arm64-v8a.apk`,
          size: 24_117_248,
          download_count: 912,
        },
      ],
    });

    return {
      status: 'ok',
      statusMessage: 'Latest APK ready (Preview Simulation)',
      latest,
      releases: [latest, older],
      fallbackReleasesUrl: GITHUB_RELEASES_URL,
      fallbackActionsUrl: GITHUB_ACTIONS_URL,
      fromCache: false,
      cachedAt: Date.now(),
      isPreview: true,
    };
  }

  return null;
}

export async function fetchReleaseData({
  fetchImpl = globalThis.fetch?.bind(globalThis),
  storage = globalThis.sessionStorage,
  forceRefresh = false,
  now = Date.now(),
  previewMode = null,
} = {}) {
  const preview = previewMode ? getPreviewFixture(previewMode) : null;
  if (preview) {
    return preview;
  }

  if (!forceRefresh) {
    const cached = readCache(storage, now);
    if (cached) {
      return cached;
    }
  }

  if (typeof fetchImpl !== 'function') {
    return createFallbackState(
      'error',
      'Fetch API unavailable in this environment. Use direct GitHub links.'
    );
  }

  const headers = {
    Accept: 'application/vnd.github+json',
  };

  try {
    const [latestRes, releasesRes] = await Promise.all([
      fetchImpl(API_LATEST_RELEASE_URL, { headers }),
      fetchImpl(API_RELEASES_URL, { headers }),
    ]);

    const rateLimited =
      latestRes.status === 403 ||
      latestRes.status === 429 ||
      releasesRes.status === 403 ||
      releasesRes.status === 429;

    if (rateLimited) {
      const fallback = createFallbackState(
        'rate-limited',
        'GitHub API unauthenticated rate limit reached. Download directly from GitHub Releases or CI Actions.'
      );
      writeCache(storage, fallback, now);
      return fallback;
    }

    let rawReleases = [];
    if (releasesRes.ok) {
      const listJson = await releasesRes.json();
      if (Array.isArray(listJson)) {
        rawReleases = listJson.filter((r) => r && !r.draft);
      }
    }

    const normalizedReleases = rawReleases
      .map(normalizeRelease)
      .filter(Boolean);

    let latest = null;
    if (latestRes.ok) {
      const latestJson = await latestRes.json();
      if (latestJson && !latestJson.draft) {
        latest = normalizeRelease(latestJson);
      }
    } else if (latestRes.status === 404 && normalizedReleases.length > 0) {
      // Repository may only have pre-releases (excluded by /releases/latest)
      latest = normalizedReleases[0];
    }

    if (!latest && normalizedReleases.length === 0) {
      const noRelease = createFallbackState(
        'no-releases',
        'No published GitHub release tag was found yet. Check GitHub Releases or Actions for CI APK builds.'
      );
      writeCache(storage, noRelease, now);
      return noRelease;
    }

    // Ensure latest is present in releases list without duplicating
    const releases =
      normalizedReleases.length > 0
        ? normalizedReleases
        : latest
          ? [latest]
          : [];

    const hasDirectApk = Boolean(latest?.apk?.downloadUrl);
    const result = {
      status: hasDirectApk ? 'ok' : 'no-apk-asset',
      statusMessage: hasDirectApk
        ? latest.prerelease
          ? 'Pre-release APK available'
          : 'Latest release verified via GitHub API'
        : 'Release found without an attached .apk asset — check Releases or Actions',
      latest,
      releases,
      fallbackReleasesUrl: GITHUB_RELEASES_URL,
      fallbackActionsUrl: GITHUB_ACTIONS_URL,
      fromCache: false,
      cachedAt: now,
    };

    writeCache(storage, result, now);
    return result;
  } catch {
    return createFallbackState(
      'error',
      'Could not reach api.github.com. Use the direct GitHub Releases or Actions links below.'
    );
  }
}
