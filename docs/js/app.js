import {
  GITHUB_ACTIONS_URL,
  GITHUB_RELEASES_URL,
  PRIOR_DOWNLOADS,
  REPO_SLUG,
} from './config.js';
import { fetchReleaseData, formatDownloadCount } from './githubApi.js';
import { renderMarkdown } from './markdown.js';

function getElements(doc = document) {
  return {
    navToggle: doc.getElementById('navToggle'),
    primaryNav: doc.getElementById('primaryNav'),
    releaseStatusBadge: doc.getElementById('releaseStatusBadge'),
    releaseStatusText: doc.getElementById('releaseStatusText'),
    previewBadge: doc.getElementById('previewBadge'),
    primaryDownloadBtn: doc.getElementById('primaryDownloadBtn'),
    primaryBtnLabel: doc.getElementById('primaryBtnLabel'),
    primaryBtnMeta: doc.getElementById('primaryBtnMeta'),
    fallbackBanner: doc.getElementById('fallbackBanner'),
    fallbackTitle: doc.getElementById('fallbackTitle'),
    fallbackDesc: doc.getElementById('fallbackDesc'),
    fallbackReleasesLink: doc.getElementById('fallbackReleasesLink'),
    fallbackActionsLink: doc.getElementById('fallbackActionsLink'),
    refreshReleaseBtn: doc.getElementById('refreshReleaseBtn'),
    statVersion: doc.getElementById('statVersion'),
    statSize: doc.getElementById('statSize'),
    statDate: doc.getElementById('statDate'),
    statDownloads: doc.getElementById('statDownloads'),
    statAssetName: doc.getElementById('statAssetName'),
    latestReleaseTitle: doc.getElementById('latestReleaseTitle'),
    latestReleaseTag: doc.getElementById('latestReleaseTag'),
    latestReleaseSubtitle: doc.getElementById('latestReleaseSubtitle'),
    latestReleaseLink: doc.getElementById('latestReleaseLink'),
    latestReleaseNotes: doc.getElementById('latestReleaseNotes'),
    changelogCount: doc.getElementById('changelogCount'),
    changelogAccordion: doc.getElementById('changelogAccordion'),
  };
}

function setStatusBadge(elBadge, elText, variant, text) {
  elBadge.classList.remove('status-loading', 'status-ok', 'status-warning', 'status-error');
  elBadge.classList.add(variant);
  elText.textContent = text;
}

function renderChangelogAccordion(doc, container, countEl, releases, state) {
  container.replaceChildren();

  if (!releases || releases.length === 0) {
    countEl.textContent = '0 releases';
    const fallbackBox = doc.createElement('div');
    fallbackBox.className = 'muted-note';

    const p = doc.createElement('p');
    p.textContent =
      state.status === 'rate-limited'
        ? 'Release history is temporarily unavailable due to GitHub API rate limiting.'
        : 'No published release tags were returned yet by the GitHub Releases API.';
    fallbackBox.appendChild(p);

    const actions = doc.createElement('div');
    actions.className = 'accordion-actions';

    const relLink = doc.createElement('a');
    relLink.href = GITHUB_RELEASES_URL;
    relLink.target = '_blank';
    relLink.rel = 'noopener noreferrer';
    relLink.className = 'chip-link';
    relLink.textContent = 'View Releases on GitHub →';

    const actLink = doc.createElement('a');
    actLink.href = GITHUB_ACTIONS_URL;
    actLink.target = '_blank';
    actLink.rel = 'noopener noreferrer';
    actLink.className = 'chip-link';
    actLink.textContent = 'View CI Builds on Actions →';

    actions.append(relLink, actLink);
    fallbackBox.appendChild(actions);
    container.appendChild(fallbackBox);
    return;
  }

  countEl.textContent = `${releases.length} release${releases.length === 1 ? '' : 's'}`;

  releases.forEach((rel, index) => {
    const item = doc.createElement('div');
    item.className = 'accordion-item';

    const panelId = `changelog-panel-${index}`;
    const trigger = doc.createElement('button');
    trigger.type = 'button';
    trigger.className = 'accordion-trigger';
    trigger.setAttribute('aria-expanded', index === 0 ? 'true' : 'false');
    trigger.setAttribute('aria-controls', panelId);

    const meta = doc.createElement('div');
    meta.className = 'accordion-meta';

    const tag = doc.createElement('span');
    tag.className = 'accordion-tag';
    tag.textContent = rel.tagName;
    meta.appendChild(tag);

    if (rel.prerelease) {
      const pre = doc.createElement('span');
      pre.className = 'version-pill';
      pre.textContent = 'Pre-release';
      meta.appendChild(pre);
    }

    const date = doc.createElement('span');
    date.className = 'accordion-date';
    date.textContent = rel.publishedDateFormatted;
    meta.appendChild(date);

    const stats = doc.createElement('span');
    stats.className = 'accordion-stats';
    if (rel.apk?.sizeFormatted) {
      stats.textContent = `${rel.apk.sizeFormatted} · ${rel.apk.downloadCountFormatted} downloads`;
    } else {
      stats.textContent = 'No .apk asset attached';
    }
    meta.appendChild(stats);

    const chevron = doc.createElementNS('http://www.w3.org/2000/svg', 'svg');
    chevron.setAttribute('viewBox', '0 0 24 24');
    chevron.setAttribute('width', '18');
    chevron.setAttribute('height', '18');
    chevron.setAttribute('fill', 'none');
    chevron.setAttribute('stroke', 'currentColor');
    chevron.setAttribute('stroke-width', '2');
    chevron.setAttribute('aria-hidden', 'true');
    chevron.classList.add('accordion-chevron');
    const polyline = doc.createElementNS('http://www.w3.org/2000/svg', 'polyline');
    polyline.setAttribute('points', '6 9 12 15 18 9');
    chevron.appendChild(polyline);

    trigger.append(meta, chevron);

    const panel = doc.createElement('div');
    panel.id = panelId;
    panel.className = 'accordion-panel';
    panel.hidden = index !== 0;

    const actions = doc.createElement('div');
    actions.className = 'accordion-actions';

    if (rel.apk?.downloadUrl) {
      const apkBtn = doc.createElement('a');
      apkBtn.href = rel.apk.downloadUrl;
      apkBtn.className = 'chip-link';
      apkBtn.textContent = `Download ${rel.apk.name} (${rel.apk.sizeFormatted ?? 'APK'})`;
      actions.appendChild(apkBtn);
    }

    const ghBtn = doc.createElement('a');
    ghBtn.href = rel.htmlUrl;
    ghBtn.target = '_blank';
    ghBtn.rel = 'noopener noreferrer';
    ghBtn.className = 'chip-link';
    ghBtn.textContent = 'View Release on GitHub →';
    actions.appendChild(ghBtn);

    const notesDiv = doc.createElement('div');
    notesDiv.className = 'markdown-body';
    notesDiv.innerHTML = renderMarkdown(rel.body);

    panel.append(actions, notesDiv);

    trigger.addEventListener('click', () => {
      const expanded = trigger.getAttribute('aria-expanded') === 'true';
      trigger.setAttribute('aria-expanded', String(!expanded));
      panel.hidden = expanded;
    });

    item.append(trigger, panel);
    container.appendChild(item);
  });
}

export function renderReleaseState(state, doc = document) {
  const els = getElements(doc);
  els.previewBadge.hidden = !state.isPreview;

  const cacheLabel = state.fromCache ? ' · Cached (1m)' : '';

  if (state.status === 'ok' && state.latest?.apk) {
    const { latest } = state;
    const { apk } = latest;

    setStatusBadge(
      els.releaseStatusBadge,
      els.releaseStatusText,
      'status-ok',
      `${latest.prerelease ? 'Pre-release' : 'Latest'} ${latest.tagName} Ready${cacheLabel}`
    );

    els.primaryDownloadBtn.href = apk.downloadUrl;
    els.primaryDownloadBtn.removeAttribute('target');
    els.primaryBtnLabel.textContent = `Download APK (${latest.tagName})`;
    
    els.fallbackBanner.hidden = true;

    els.statVersion.textContent = latest.tagName;
    els.statSize.textContent = apk.sizeFormatted ?? '—';
    els.statDate.textContent = latest.publishedDateFormatted;
    // All versions add up, so a new release never resets the count.
    const total = PRIOR_DOWNLOADS + (state.releases || []).reduce((n, r) => n + (r.totalApkDownloads || 0), 0);
    els.statDownloads.textContent = formatDownloadCount(total);
    els.primaryBtnMeta.textContent = `${apk.sizeFormatted ?? 'ARM64'} · ${formatDownloadCount(total)} total downloads`;
    els.statAssetName.textContent = apk.name;

    els.latestReleaseTitle.textContent = latest.title;
    els.latestReleaseTag.textContent = latest.tagName;
    els.latestReleaseSubtitle.textContent = `Published ${latest.publishedDateFormatted} · ${apk.name} (${apk.sizeFormatted ?? 'APK'})`;
    els.latestReleaseLink.href = latest.htmlUrl;
    els.latestReleaseNotes.innerHTML = renderMarkdown(latest.body);
  } else if (state.status === 'no-apk-asset' && state.latest) {
    const { latest } = state;
    setStatusBadge(
      els.releaseStatusBadge,
      els.releaseStatusText,
      'status-warning',
      `${latest.tagName} Found · APK Pending${cacheLabel}`
    );

    els.primaryDownloadBtn.href = latest.htmlUrl || GITHUB_RELEASES_URL;
    els.primaryDownloadBtn.setAttribute('target', '_blank');
    els.primaryBtnLabel.textContent = 'Download via GitHub Releases';
    els.primaryBtnMeta.textContent = `${latest.tagName} · Check Releases or Actions`;

    els.fallbackTitle.textContent = `Release ${latest.tagName} has no attached .apk asset yet`;
    els.fallbackDesc.textContent =
      'The release tag exists, but no APK binary was attached. Check the GitHub Release page or recent GitHub Actions workflow artifacts.';
    els.fallbackBanner.hidden = false;

    els.statVersion.textContent = latest.tagName;
    els.statSize.textContent = 'Pending';
    els.statDate.textContent = latest.publishedDateFormatted;
    els.statDownloads.textContent = formatDownloadCount(PRIOR_DOWNLOADS);
    els.statAssetName.textContent = 'Check GitHub Releases / Actions';

    els.latestReleaseTitle.textContent = latest.title;
    els.latestReleaseTag.textContent = latest.tagName;
    els.latestReleaseSubtitle.textContent = `Published ${latest.publishedDateFormatted} · No .apk attached`;
    els.latestReleaseLink.href = latest.htmlUrl;
    els.latestReleaseNotes.innerHTML = renderMarkdown(latest.body);
  } else {
    const isRateLimited = state.status === 'rate-limited';
    const isNoReleases = state.status === 'no-releases';

    setStatusBadge(
      els.releaseStatusBadge,
      els.releaseStatusText,
      isRateLimited ? 'status-error' : 'status-warning',
      isRateLimited
        ? `GitHub API Rate Limit · Direct Links${cacheLabel}`
        : isNoReleases
          ? `No Release Tag Yet · Direct GitHub Links${cacheLabel}`
          : 'API Unavailable · Direct GitHub Links'
    );

    els.primaryDownloadBtn.href = GITHUB_RELEASES_URL;
    els.primaryDownloadBtn.setAttribute('target', '_blank');
    els.primaryBtnLabel.textContent = 'Download APK on GitHub';
    els.primaryBtnMeta.textContent = 'Releases & CI Actions Fallback';

    els.fallbackTitle.textContent = isRateLimited
      ? 'GitHub API Rate Limit Reached'
      : isNoReleases
        ? 'No Formal Release Tag Found Yet'
        : 'GitHub API Temporarily Unavailable';
    els.fallbackDesc.textContent = state.statusMessage;
    els.fallbackReleasesLink.href = state.fallbackReleasesUrl || GITHUB_RELEASES_URL;
    els.fallbackActionsLink.href = state.fallbackActionsUrl || GITHUB_ACTIONS_URL;
    els.fallbackBanner.hidden = false;

    els.statVersion.textContent = isNoReleases ? 'None yet' : 'Fallback';
    els.statSize.textContent = 'ARM64 APK';
    els.statDate.textContent = 'Check GitHub';
    els.statDownloads.textContent = '—';
    els.statAssetName.textContent = `${REPO_SLUG} (Releases / Actions)`;

    els.latestReleaseTitle.textContent = 'Direct GitHub Distribution';
    els.latestReleaseTag.textContent = isRateLimited ? 'Rate Limited' : 'Fallback';
    els.latestReleaseSubtitle.textContent = state.statusMessage;
    els.latestReleaseLink.href = GITHUB_RELEASES_URL;
    els.latestReleaseNotes.innerHTML = '';

    const noteP = doc.createElement('p');
    noteP.textContent =
      'Download signed builds from GitHub Releases, or grab the latest automated CI build artifacts from GitHub Actions.';
    els.latestReleaseNotes.appendChild(noteP);
  }

  renderChangelogAccordion(
    doc,
    els.changelogAccordion,
    els.changelogCount,
    state.releases,
    state
  );
}

export async function initApp({
  doc = document,
  locationSearch = globalThis.location?.search ?? '',
  fetchImpl,
  storage,
} = {}) {
  const els = getElements(doc);

  // Mobile navigation toggle
  if (els.navToggle && els.primaryNav) {
    els.navToggle.addEventListener('click', () => {
      const open = els.primaryNav.classList.toggle('open');
      els.navToggle.setAttribute('aria-expanded', String(open));
    });

    els.primaryNav.querySelectorAll('a').forEach((link) => {
      link.addEventListener('click', () => {
        els.primaryNav.classList.remove('open');
        els.navToggle.setAttribute('aria-expanded', 'false');
      });
    });
  }

  const params = new URLSearchParams(locationSearch);
  const previewMode = params.get('preview');

  const load = async (forceRefresh = false) => {
    if (els.refreshReleaseBtn) {
      els.refreshReleaseBtn.classList.add('spinning');
      els.refreshReleaseBtn.disabled = true;
    }
    try {
      const state = await fetchReleaseData({
        fetchImpl,
        storage,
        forceRefresh,
        previewMode,
      });
      renderReleaseState(state, doc);
    } finally {
      if (els.refreshReleaseBtn) {
        els.refreshReleaseBtn.classList.remove('spinning');
        els.refreshReleaseBtn.disabled = false;
      }
    }
  };

  if (els.refreshReleaseBtn) {
    els.refreshReleaseBtn.addEventListener('click', () => load(true));
  }

  await load(false);
}

if (typeof window !== 'undefined' && typeof document !== 'undefined') {
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => {
      initApp();
    });
  } else {
    initApp();
  }
}
