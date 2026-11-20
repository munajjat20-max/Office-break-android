with open("scripts/apply_v264_and_build.py", "r", encoding="utf-8") as f:
    s = f.read()

start_marker = "# 1C. Replace 3-tab LRU eviction in openEditor()"
end_marker = "# 1F. Bump version strings in index.html"
p1 = s.index(start_marker)
p2 = s.index(end_marker)

replacement = r'''# 1C. Replace 3-tab LRU eviction in openEditor() with unlimited Document Registry + Smart Memory Management
old_tab_init = """        if (!window.__obMountedTabs) window.__obMountedTabs = new Map();"""
new_tab_init = """        if (!window.__obMountedTabs) window.__obMountedTabs = new Map();
        window.__obOpenTabs = window.__obMountedTabs;
        if (!Array.isArray(window.__obTabOrder)) window.__obTabOrder = [];
        if (window.__obTabOrder.indexOf(meta.id) === -1) {
          window.__obTabOrder.push(meta.id);
        }"""
assert old_tab_init in idx, "old_tab_init not found in index.html"
idx = idx.replace(old_tab_init, new_tab_init, 1)

old_tab_reuse = """        if (tabEntry && tabEntry.iframe && tabEntry.iframe.isConnected && !startInPrintMode) {
          tabEntry.meta = meta;
          tabEntry.iframe.id = "ob-engine-frame";"""
new_tab_reuse = """        if (tabEntry && tabEntry.iframe && tabEntry.iframe.isConnected && !startInPrintMode) {
          tabEntry.meta = meta;
          tabEntry.hibernated = false;
          tabEntry.lastActive = Date.now();
          tabEntry.iframe.id = "ob-engine-frame";"""
assert old_tab_reuse in idx, "old_tab_reuse not found in index.html"
idx = idx.replace(old_tab_reuse, new_tab_reuse, 1)

old_tab_eviction = """          // N13: Dynamic mounted-tab limit based on navigator.deviceMemory (>=8->5, >=4->3, else 2)
          const maxMountedTabs = (window.OfficeBreakAndroid && window.OfficeBreakAndroid.getMountedTabLimit)
            ? window.OfficeBreakAndroid.getMountedTabLimit()
            : 3;
          while (window.__obMountedTabs.size >= maxMountedTabs && !window.__obMountedTabs.has(meta.id)) {
            const oldestKey = window.__obMountedTabs.keys().next().value;
            const oldest = window.__obMountedTabs.get(oldestKey);
            if (oldest && oldest.iframe) {
              try {
                if (oldest.iframe.contentWindow && typeof oldest.iframe.contentWindow.obFlushAtomicAutoSave === "function") {
                  await oldest.iframe.contentWindow.obFlushAtomicAutoSave("lru-evict");
                }
              } catch (flushErr) {
                console.warn("[OfficeBreak] LRU tab flush warning:", flushErr);
              }
              try { oldest.iframe.remove(); } catch (_) {}
            }
            window.__obMountedTabs.delete(oldestKey);
            showToast("Unloaded background tab to conserve memory");
          }"""

new_tab_registry = """          // Bug A Fix: Never automatically close or evict older open tabs when opening a new document.
          // Check memory health and hibernate background iframes only under critical memory pressure
          // after flushing their unsaved state to IndexedDB.
          if (typeof window.__obCheckMemoryHealth === "function") {
            try { await window.__obCheckMemoryHealth(meta.id); } catch (_) {}
          }"""

assert old_tab_eviction in idx, "old_tab_eviction not found in index.html"
idx = idx.replace(old_tab_eviction, new_tab_registry, 1)

# 1D. Add Home Page File Deletion Confirmation Dialog (Bug D) & hook Android Back (wbOnAndroidBackPressed)
old_android_back = """      // N2: Back button handler returning boolean and syncing setBackIntercept
      window.wbOnAndroidBackPressed = function () {"""

new_delete_dialog_and_back = """      // =====================================================================
      // BUG D: HOME PAGE FILE DELETION CONFIRMATION DIALOG
      // =====================================================================
      const deleteModalState = {
        open: false,
        projectId: null,
        title: "",
        byteSize: 0,
        formattedSize: "0 B",
        inFlight: false,
        modalEl: null
      };
      window.__obDeleteModalState = deleteModalState;

      function ensureDeleteConfirmModal() {
        if (deleteModalState.modalEl && document.body.contains(deleteModalState.modalEl)) {
          return deleteModalState.modalEl;
        }
        const modal = document.createElement("div");
        modal.id = "ob-delete-confirm-modal";
        modal.setAttribute("role", "dialog");
        modal.setAttribute("aria-modal", "true");
        modal.setAttribute("aria-labelledby", "ob-delete-modal-title");
        modal.style.cssText = "position:fixed;inset:0;z-index:10050;display:none;align-items:center;justify-content:center;background:rgba(0,0,0,0.74);backdrop-filter:blur(6px);padding:16px;";
        modal.innerHTML =
          '<div id="ob-delete-modal-card" style="width:100%;max-width:400px;background:#12131a;border:1px solid rgba(248,113,113,0.38);border-radius:16px;box-shadow:0 20px 50px rgba(0,0,0,0.85);padding:20px;color:#f3f4f6;font-family:inherit;">' +
            '<div style="display:flex;align-items:center;gap:10px;margin-bottom:12px;">' +
              '<div style="width:36px;height:36px;border-radius:10px;background:rgba(239,68,68,0.16);border:1px solid rgba(239,68,68,0.35);display:flex;align-items:center;justify-content:center;color:#f87171;font-size:18px;flex-shrink:0;">🗑</div>' +
              '<div>' +
                '<div id="ob-delete-modal-title" style="font-size:15px;font-weight:800;letter-spacing:0.04em;color:#f87171;">DELETE FILE?</div>' +
                '<div style="font-size:12px;color:#9ca3af;margin-top:2px;">Are you sure you want to permanently delete this file?</div>' +
              '</div>' +
            '</div>' +
            '<div style="background:rgba(255,255,255,0.04);border:1px solid rgba(255,255,255,0.09);border-radius:10px;padding:11px 13px;margin-bottom:14px;">' +
              '<div style="font-size:11px;color:#9ca3af;margin-bottom:3px;">File: <strong id="ob-delete-modal-filename" style="color:#f9fafb;word-break:break-all;"></strong></div>' +
              '<div style="font-size:11px;color:#9ca3af;">Size: <strong id="ob-delete-modal-filesize" style="color:#d1d5db;"></strong></div>' +
            '</div>' +
            '<div style="font-size:11.5px;color:#fca5a5;margin-bottom:18px;line-height:1.4;">This action cannot be undone.</div>' +
            '<div style="display:flex;align-items:center;justify-content:flex-end;gap:10px;">' +
              '<button type="button" id="ob-delete-modal-cancel-btn" style="padding:8px 16px;border-radius:9px;border:1px solid rgba(255,255,255,0.16);background:rgba(255,255,255,0.06);color:#e5e7eb;font-size:12px;font-weight:700;cursor:pointer;">CANCEL</button>' +
              '<button type="button" id="ob-delete-modal-ok-btn" style="padding:8px 18px;border-radius:9px;border:1px solid rgba(239,68,68,0.55);background:linear-gradient(135deg,#dc2626,#b91c1c);color:#ffffff;font-size:12px;font-weight:800;cursor:pointer;">OK</button>' +
            '</div>' +
          '</div>';
        document.body.appendChild(modal);
        deleteModalState.modalEl = modal;

        const cancelBtn = modal.querySelector("#ob-delete-modal-cancel-btn");
        const okBtn = modal.querySelector("#ob-delete-modal-ok-btn");
        const cardEl = modal.querySelector("#ob-delete-modal-card");

        if (cancelBtn) {
          cancelBtn.addEventListener("click", function (ev) {
            ev.stopPropagation();
            window.obCancelDeleteProject("cancel-button");
          });
        }
        if (okBtn) {
          okBtn.addEventListener("click", function (ev) {
            ev.stopPropagation();
            window.obConfirmDeleteProject();
          });
        }
        if (cardEl) {
          cardEl.addEventListener("click", function (ev) {
            ev.stopPropagation();
          });
        }
        modal.addEventListener("click", function () {
          window.obCancelDeleteProject("backdrop");
        });
        return modal;
      }

      window.obRequestDeleteProject = async function (projectId) {
        if (deleteModalState.inFlight) return { status: "busy" };
        if (!projectId || typeof projectId !== "string") {
          showToast("Cannot delete: invalid file reference");
          return { status: "error", reason: "invalid-id" };
        }
        let meta = null;
        try {
          meta = await Shared.getProjectMeta(projectId);
        } catch (_) {
          meta = null;
        }
        if (!meta || !meta.id || meta.id !== projectId) {
          showToast("Cannot delete: file metadata unavailable");
          return { status: "error", reason: "not-found" };
        }
        const byteSize = typeof meta.byteSize === "number" && meta.byteSize >= 0 ? meta.byteSize : 0;
        const formattedSize = (Shared && typeof Shared.formatByteSize === "function")
          ? Shared.formatByteSize(byteSize)
          : (byteSize + " B");
        const fullFileName = meta.title || "Untitled";

        const modal = ensureDeleteConfirmModal();
        const fnEl = modal.querySelector("#ob-delete-modal-filename");
        const fsEl = modal.querySelector("#ob-delete-modal-filesize");
        const okBtn = modal.querySelector("#ob-delete-modal-ok-btn");
        if (fnEl) fnEl.textContent = fullFileName;
        if (fsEl) fsEl.textContent = formattedSize;
        if (okBtn) okBtn.disabled = false;

        deleteModalState.open = true;
        deleteModalState.projectId = meta.id;
        deleteModalState.title = fullFileName;
        deleteModalState.byteSize = byteSize;
        deleteModalState.formattedSize = formattedSize;
        deleteModalState.inFlight = false;
        modal.style.display = "flex";
        return {
          status: "prompted",
          projectId: meta.id,
          title: fullFileName,
          byteSize: byteSize,
          formattedSize: formattedSize
        };
      };

      window.obCancelDeleteProject = function (reason) {
        if (deleteModalState.inFlight) return false;
        const modal = deleteModalState.modalEl || document.getElementById("ob-delete-confirm-modal");
        if (modal) modal.style.display = "none";
        deleteModalState.open = false;
        deleteModalState.projectId = null;
        deleteModalState.title = "";
        deleteModalState.byteSize = 0;
        deleteModalState.formattedSize = "0 B";
        return { status: "cancelled", reason: reason || "cancel" };
      };

      window.obConfirmDeleteProject = async function () {
        if (!deleteModalState.open || deleteModalState.inFlight) {
          return { status: "ignored" };
        }
        const targetId = deleteModalState.projectId;
        const targetTitle = deleteModalState.title || "File";
        if (!targetId) {
          window.obCancelDeleteProject("missing-target");
          showToast("Deletion cancelled: invalid file target");
          return { status: "error", reason: "missing-target" };
        }
        deleteModalState.inFlight = true;
        const modal = deleteModalState.modalEl || document.getElementById("ob-delete-confirm-modal");
        const okBtn = modal ? modal.querySelector("#ob-delete-modal-ok-btn") : null;
        if (okBtn) okBtn.disabled = true;

        try {
          const verifyMeta = await Shared.getProjectMeta(targetId);
          if (!verifyMeta || verifyMeta.id !== targetId) {
            deleteModalState.inFlight = false;
            window.obCancelDeleteProject("stale-meta");
            showToast("Could not delete: file no longer exists");
            await refreshFeed();
            return { status: "error", reason: "stale-meta" };
          }
          await Shared.deleteProjectAtomic(targetId);
          if (window.__obMountedTabs && window.__obMountedTabs.has(targetId)) {
            const entry = window.__obMountedTabs.get(targetId);
            if (entry && entry.iframe) {
              try { entry.iframe.remove(); } catch (_) {}
            }
            window.__obMountedTabs.delete(targetId);
            window.__obTabOrder = (window.__obTabOrder || []).filter(function (id) { return id !== targetId; });
            if (typeof window.__obRenderMultiTabStrip === "function") {
              window.__obRenderMultiTabStrip();
            }
          }
          deleteModalState.inFlight = false;
          window.obCancelDeleteProject("confirmed");
          await refreshFeed();
          showToast("Deleted " + targetTitle);
          return { status: "deleted", projectId: targetId, title: targetTitle };
        } catch (err) {
          deleteModalState.inFlight = false;
          if (okBtn) okBtn.disabled = false;
          window.obCancelDeleteProject("exception");
          showToast("Failed to delete " + targetTitle);
          return { status: "error", reason: String(err && err.message || err) };
        }
      };

      // N2: Back button handler returning boolean and syncing setBackIntercept
      window.wbOnAndroidBackPressed = function () {
        if (window.__obDeleteModalState && window.__obDeleteModalState.open) {
          window.obCancelDeleteProject("android-back");
          return true;
        }"""

assert old_android_back in idx, "old_android_back not found in index.html"
idx = idx.replace(old_android_back, new_delete_dialog_and_back, 1)

# 1E. Replace renderMultiTabStrip & closeMountedTab with Bug A Memory Manager + Bug B Horizontal Tab Dragging
old_multi_tab_section = """  function renderMultiTabStrip() {
    initTopBarControls();
    const strip = document.getElementById("ob-open-tabs-strip");
    if (!strip || !window.__obMountedTabs) return;
    strip.innerHTML = "";
    const activeId = window.__obActiveProjectId;
    window.__obMountedTabs.forEach(function (entry, pid) {
      const meta = entry.meta || {};
      const appType = meta.appType || "docbreak";
      const badge = appType === "eclipsebreak" ? "X" : (appType === "slidebreak" ? "P" : "W");
      const badgeColor = appType === "eclipsebreak" ? "#10b981" : (appType === "slidebreak" ? "#f97316" : "#2563eb");
      const pill = document.createElement("div");
      pill.className = "ob-doc-tab-pill expanded-name" + (pid === activeId ? " active" : "");
      pill.setAttribute("data-tab-id", pid);
      pill.setAttribute("data-app", appType);
      pill.title = meta.title || "Untitled";
      const dirtyDot = entry.dirty ? '<span style="color:#38bdf8;font-size:10px;" title="Modified">●</span>' : '';
      pill.innerHTML = `<span style="background:${badgeColor};color:#fff;font-weight:700;padding:1px 5px;border-radius:4px;font-size:10px;flex-shrink:0;">${badge}</span><span class="ob-tab-title-text">${meta.title || "Untitled"}</span>${dirtyDot}<span class="ob-tab-close-x" title="Close Tab (Ctrl+W)">×</span>`;
      pill.addEventListener("click", function (ev) {
        if (ev.target && ev.target.classList.contains("ob-tab-close-x")) {
          ev.stopPropagation();
          closeMountedTab(pid);
          return;
        }
        if (pid !== window.__obActiveProjectId) {
          if (window.obOpenEditor) window.obOpenEditor(pid);
        }
      });
      strip.appendChild(pill);
    });
  }
  window.__obRenderMultiTabStrip = renderMultiTabStrip;

  function closeMountedTab(pid) {
    if (!window.__obMountedTabs || !window.__obMountedTabs.has(pid)) return;
    const entry = window.__obMountedTabs.get(pid);
    if (entry && entry.iframe) {
      try {
        if (entry.iframe.contentWindow) {
          entry.iframe.contentWindow.postMessage({ type: "ob:flush-save" }, (window.__obTargetOrigin ? window.__obTargetOrigin() : "*"));
        }
      } catch (_) {}
      setTimeout(function () {
        try { entry.iframe.remove(); } catch (_) {}
      }, 150);
    }
    window.__obMountedTabs.delete(pid);
    if (window.__obExpandedTabId === pid) window.__obExpandedTabId = null;
    if (window.__obActiveProjectId === pid) {
      const remaining = Array.from(window.__obMountedTabs.keys());
      if (remaining.length > 0 && window.obOpenEditor) {
        window.obOpenEditor(remaining[remaining.length - 1]);
      } else {
        const backBtn = document.getElementById("ob-btn-back-hub");
        if (backBtn) backBtn.click();
      }
    } else {
      renderMultiTabStrip();
    }
  }"""

new_multi_tab_section = """  // =====================================================================
  // BUG A & BUG B: UNLIMITED TAB DOCUMENT REGISTRY, SMART MEMORY MANAGER,
  // AND ISOLATED HORIZONTAL TAB DRAG-AND-REORDER
  // =====================================================================
  if (!window.__obMountedTabs) {
    window.__obMountedTabs = new Map();
  }
  window.__obOpenTabs = window.__obMountedTabs;
  if (!Array.isArray(window.__obTabOrder)) {
    window.__obTabOrder = [];
  }

  function syncTabOrderWithRegistry() {
    if (!window.__obMountedTabs) return [];
    const validIds = new Set(window.__obMountedTabs.keys());
    window.__obTabOrder = (window.__obTabOrder || []).filter(function (id) {
      return validIds.has(id);
    });
    window.__obMountedTabs.forEach(function (_entry, id) {
      if (window.__obTabOrder.indexOf(id) === -1) {
        window.__obTabOrder.push(id);
      }
    });
    return window.__obTabOrder;
  }

  window.__obSoftHibernateThreshold = 16;
  window.__obCheckMemoryHealth = async function (incomingProjectId) {
    if (!window.__obMountedTabs) return { hibernatedCount: 0 };
    let liveCount = 0;
    window.__obMountedTabs.forEach(function (entry) {
      if (entry && entry.iframe && !entry.hibernated) liveCount++;
    });
    let highHeapPressure = false;
    try {
      if (window.performance && performance.memory && performance.memory.jsHeapSizeLimit > 0) {
        const ratio = performance.memory.usedJSHeapSize / performance.memory.jsHeapSizeLimit;
        if (ratio > 0.84) highHeapPressure = true;
      }
    } catch (_) {}
    if (liveCount >= window.__obSoftHibernateThreshold || highHeapPressure) {
      return await window.__obOnMemoryPressure(highHeapPressure ? "critical" : "moderate", incomingProjectId);
    }
    return { hibernatedCount: 0 };
  };

  window.__obOnMemoryPressure = async function (level, protectedProjectId) {
    if (!window.__obMountedTabs) return { hibernatedCount: 0, openTabCount: 0 };
    if (typeof window.obFlushAtomicAutoSave === "function") {
      try { await window.obFlushAtomicAutoSave("memory-pressure"); } catch (_) {}
    }
    const candidates = [];
    window.__obMountedTabs.forEach(function (entry, pid) {
      if (pid !== window.__obActiveProjectId && pid !== protectedProjectId && entry && entry.iframe && !entry.hibernated) {
        candidates.push({ pid: pid, entry: entry, lastActive: entry.lastActive || 0 });
      }
    });
    candidates.sort(function (a, b) { return a.lastActive - b.lastActive; });
    const maxToHibernate = (level === "critical" || level === "TRIM_MEMORY_RUNNING_CRITICAL")
      ? Math.max(1, Math.ceil(candidates.length / 2))
      : (candidates.length > 0 ? 1 : 0);
    let hibernatedCount = 0;
    for (let i = 0; i < Math.min(maxToHibernate, candidates.length); i++) {
      const c = candidates[i];
      try {
        if (c.entry.iframe && c.entry.iframe.contentWindow) {
          c.entry.iframe.contentWindow.postMessage({ type: "ob:flush-save" }, (window.__obTargetOrigin ? window.__obTargetOrigin() : "*"));
        }
      } catch (_) {}
      try {
        if (c.entry.iframe) c.entry.iframe.remove();
      } catch (_) {}
      c.entry.iframe = null;
      c.entry.hibernated = true;
      hibernatedCount++;
    }
    if (hibernatedCount > 0) {
      renderMultiTabStrip();
    }
    return {
      hibernatedCount: hibernatedCount,
      openTabCount: window.__obMountedTabs.size
    };
  };

  const TAB_DRAG_THRESHOLD_PX = 8;
  const tabDragState = {
    active: false,
    dragging: false,
    pointerId: null,
    tabId: null,
    pillEl: null,
    startX: 0,
    startY: 0,
    currentX: 0,
    suppressClickUntil: 0,
    autoScrollRaf: null
  };

  function stopTabAutoScroll() {
    if (tabDragState.autoScrollRaf) {
      cancelAnimationFrame(tabDragState.autoScrollRaf);
      tabDragState.autoScrollRaf = null;
    }
  }

  function updateTabOrderFromDom() {
    const strip = document.getElementById("ob-open-tabs-strip");
    if (!strip) return;
    const pills = strip.querySelectorAll(".ob-doc-tab-pill[data-tab-id]");
    const nextOrder = [];
    pills.forEach(function (el) {
      const id = el.getAttribute("data-tab-id");
      if (id && nextOrder.indexOf(id) === -1) {
        nextOrder.push(id);
      }
    });
    if (nextOrder.length > 0) {
      window.__obTabOrder = nextOrder;
    }
  }

  function reorderDraggedTabAtClientX(clientX) {
    const strip = document.getElementById("ob-open-tabs-strip");
    if (!strip || !tabDragState.pillEl) return false;
    const pills = Array.from(strip.querySelectorAll(".ob-doc-tab-pill[data-tab-id]"));
    if (pills.length <= 1) return false;
    let targetInsertBefore = null;
    for (let i = 0; i < pills.length; i++) {
      const p = pills[i];
      if (p === tabDragState.pillEl) continue;
      const rect = p.getBoundingClientRect();
      const midX = rect.left + rect.width * 0.5;
      if (clientX < midX) {
        targetInsertBefore = p;
        break;
      }
    }
    const currentNext = tabDragState.pillEl.nextElementSibling;
    if (targetInsertBefore !== tabDragState.pillEl && currentNext !== targetInsertBefore) {
      strip.insertBefore(tabDragState.pillEl, targetInsertBefore);
      updateTabOrderFromDom();
      return true;
    }
    return false;
  }

  function runTabStripEdgeAutoScroll() {
    const strip = document.getElementById("ob-open-tabs-strip");
    if (!tabDragState.active || !tabDragState.dragging || !strip) {
      stopTabAutoScroll();
      return;
    }
    const stripRect = strip.getBoundingClientRect();
    const edgeZone = 32;
    let delta = 0;
    if (tabDragState.currentX < stripRect.left + edgeZone) {
      delta = -Math.max(2, Math.min(10, Math.round((stripRect.left + edgeZone - tabDragState.currentX) * 0.35)));
    } else if (tabDragState.currentX > stripRect.right - edgeZone) {
      delta = Math.max(2, Math.min(10, Math.round((tabDragState.currentX - (stripRect.right - edgeZone)) * 0.35)));
    }
    if (delta !== 0) {
      strip.scrollLeft += delta;
      reorderDraggedTabAtClientX(tabDragState.currentX);
    }
    tabDragState.autoScrollRaf = requestAnimationFrame(runTabStripEdgeAutoScroll);
  }

  function finishTabDrag(cancelled) {
    if (!tabDragState.active) return;
    stopTabAutoScroll();
    const pill = tabDragState.pillEl;
    const wasDragging = tabDragState.dragging;
    if (pill) {
      pill.classList.remove("ob-tab-dragging");
      pill.style.transform = "";
      try {
        if (tabDragState.pointerId !== null && pill.releasePointerCapture) {
          pill.releasePointerCapture(tabDragState.pointerId);
        }
      } catch (_) {}
    }
    if (wasDragging && !cancelled) {
      updateTabOrderFromDom();
      tabDragState.suppressClickUntil = Date.now() + 220;
    }
    tabDragState.active = false;
    tabDragState.dragging = false;
    tabDragState.pointerId = null;
    tabDragState.tabId = null;
    tabDragState.pillEl = null;
  }

  window.obMoveTabToIndex = function (tabId, targetIndex) {
    syncTabOrderWithRegistry();
    const curIdx = window.__obTabOrder.indexOf(tabId);
    if (curIdx === -1) return false;
    const clamped = Math.max(0, Math.min(window.__obTabOrder.length - 1, targetIndex));
    window.__obTabOrder.splice(curIdx, 1);
    window.__obTabOrder.splice(clamped, 0, tabId);
    renderMultiTabStrip();
    return true;
  };

  function attachTabPillDragAndClickHandlers(pill, pid) {
    pill.addEventListener("pointerdown", function (ev) {
      const closeEl = ev.target && ev.target.closest ? ev.target.closest(".ob-tab-close-x") : null;
      if (closeEl) {
        ev.stopPropagation();
        return;
      }
      if (ev.button !== undefined && ev.button !== 0) return;
      ev.stopPropagation();
      tabDragState.active = true;
      tabDragState.dragging = false;
      tabDragState.pointerId = ev.pointerId;
      tabDragState.tabId = pid;
      tabDragState.pillEl = pill;
      tabDragState.startX = ev.clientX;
      tabDragState.startY = ev.clientY;
      tabDragState.currentX = ev.clientX;
      try {
        if (pill.setPointerCapture && ev.pointerId !== undefined) {
          pill.setPointerCapture(ev.pointerId);
        }
      } catch (_) {}
    });

    pill.addEventListener("pointermove", function (ev) {
      if (!tabDragState.active || tabDragState.pillEl !== pill) return;
      if (tabDragState.pointerId !== null && ev.pointerId !== undefined && ev.pointerId !== tabDragState.pointerId) return;
      ev.stopPropagation();
      const dx = ev.clientX - tabDragState.startX;
      const dy = ev.clientY - tabDragState.startY;
      tabDragState.currentX = ev.clientX;
      if (!tabDragState.dragging) {
        if (Math.abs(dx) >= TAB_DRAG_THRESHOLD_PX && Math.abs(dx) >= Math.abs(dy) * 0.75) {
          tabDragState.dragging = true;
          pill.classList.add("ob-tab-dragging");
          runTabStripEdgeAutoScroll();
        }
      }
      if (tabDragState.dragging) {
        if (ev.cancelable) ev.preventDefault();
        reorderDraggedTabAtClientX(ev.clientX);
      }
    });

    pill.addEventListener("pointerup", function (ev) {
      if (!tabDragState.active || tabDragState.pillEl !== pill) return;
      ev.stopPropagation();
      const wasDragging = tabDragState.dragging;
      finishTabDrag(false);
      if (!wasDragging) {
        const closeEl = ev.target && ev.target.closest ? ev.target.closest(".ob-tab-close-x") : null;
        if (closeEl) {
          closeMountedTab(pid);
        } else if (pid !== window.__obActiveProjectId) {
          if (window.obOpenEditor) window.obOpenEditor(pid);
        }
      }
    });

    pill.addEventListener("pointercancel", function (ev) {
      if (!tabDragState.active || tabDragState.pillEl !== pill) return;
      ev.stopPropagation();
      finishTabDrag(true);
    });

    pill.addEventListener("click", function (ev) {
      ev.stopPropagation();
      if (Date.now() < tabDragState.suppressClickUntil) {
        ev.preventDefault();
        return;
      }
      const closeEl = ev.target && ev.target.closest ? ev.target.closest(".ob-tab-close-x") : null;
      if (closeEl) {
        closeMountedTab(pid);
        return;
      }
      if (pid !== window.__obActiveProjectId) {
        if (window.obOpenEditor) window.obOpenEditor(pid);
      }
    });
  }

  function renderMultiTabStrip() {
    initTopBarControls();
    const strip = document.getElementById("ob-open-tabs-strip");
    if (!strip || !window.__obMountedTabs) return;
    strip.innerHTML = "";
    const activeId = window.__obActiveProjectId;
    const orderedIds = syncTabOrderWithRegistry();
    orderedIds.forEach(function (pid, idx) {
      const entry = window.__obMountedTabs.get(pid);
      if (!entry) return;
      const meta = entry.meta || {};
      const appType = meta.appType || "docbreak";
      const badge = appType === "eclipsebreak" ? "X" : (appType === "slidebreak" ? "P" : "W");
      const badgeColor = appType === "eclipsebreak" ? "#10b981" : (appType === "slidebreak" ? "#f97316" : "#2563eb");
      const pill = document.createElement("div");
      pill.className = "ob-doc-tab-pill expanded-name" + (pid === activeId ? " active" : "") + (entry.hibernated ? " ob-tab-hibernated" : "");
      pill.setAttribute("data-tab-id", pid);
      pill.setAttribute("data-tab-index", String(idx));
      pill.setAttribute("data-app", appType);
      pill.title = (meta.title || "Untitled") + (entry.hibernated ? " (Saved in background)" : "");
      const dirtyDot = entry.dirty ? '<span style="color:#38bdf8;font-size:10px;" title="Modified">●</span>' : '';
      const safeTitle = String(meta.title || "Untitled").replace(/</g, "&lt;");
      pill.innerHTML = `<span style="background:${badgeColor};color:#fff;font-weight:700;padding:1px 5px;border-radius:4px;font-size:10px;flex-shrink:0;">${badge}</span><span class="ob-tab-title-text">${safeTitle}</span>${dirtyDot}<span class="ob-tab-close-x" title="Close Tab (Ctrl+W)">×</span>`;
      attachTabPillDragAndClickHandlers(pill, pid);
      strip.appendChild(pill);
    });
  }
  window.__obRenderMultiTabStrip = renderMultiTabStrip;

  function closeMountedTab(pid) {
    if (!window.__obMountedTabs || !window.__obMountedTabs.has(pid)) return;
    const orderBeforeClose = syncTabOrderWithRegistry().slice();
    const closedIdx = orderBeforeClose.indexOf(pid);
    const entry = window.__obMountedTabs.get(pid);
    if (entry && entry.iframe) {
      try {
        if (entry.iframe.contentWindow) {
          entry.iframe.contentWindow.postMessage({ type: "ob:flush-save" }, (window.__obTargetOrigin ? window.__obTargetOrigin() : "*"));
        }
      } catch (_) {}
      setTimeout(function () {
        try { entry.iframe.remove(); } catch (_) {}
      }, 150);
    }
    window.__obMountedTabs.delete(pid);
    window.__obTabOrder = (window.__obTabOrder || []).filter(function (id) { return id !== pid; });
    if (window.__obExpandedTabId === pid) window.__obExpandedTabId = null;
    if (window.__obActiveProjectId === pid) {
      const remaining = syncTabOrderWithRegistry();
      if (remaining.length > 0 && window.obOpenEditor) {
        const nextIdx = Math.max(0, Math.min(remaining.length - 1, closedIdx >= 0 ? closedIdx : remaining.length - 1));
        window.obOpenEditor(remaining[nextIdx]);
      } else {
        const backBtn = document.getElementById("ob-btn-back-hub");
        if (backBtn) backBtn.click();
      }
    } else {
      renderMultiTabStrip();
    }
  }"""

assert old_multi_tab_section in idx, "old_multi_tab_section not found in index.html"
idx = idx.replace(old_multi_tab_section, new_multi_tab_section, 1)

'''

s_new = s[:p1] + replacement + s[p2:]
with open("scripts/apply_v264_and_build.py", "w", encoding="utf-8") as f:
    f.write(s_new)
print("Successfully updated scripts/apply_v264_and_build.py")
