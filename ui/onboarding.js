/**
 * First-launch Initial Setup walkthrough for Proton.
 *
 * Pure state/persistence helpers are exported cleanly for unit tests without a DOM.
 */

export const ONBOARDING_STORAGE_KEY = "proton.onboarding.done";

export const ONBOARDING_STEPS = /** @type {const} */ ([
  "welcome",
  "appearance",
  "agent",
  "workspace",
]);

/**
 * Clamp a step index to valid onboarding step bounds.
 * @param {number} index
 * @returns {number}
 */
export function clampStep(index) {
  if (!Number.isFinite(index)) return 0;
  return Math.max(0, Math.min(ONBOARDING_STEPS.length - 1, Math.trunc(index)));
}

/**
 * Determine whether the setup dialog should auto-open at boot.
 * Only opens in the native desktop shell (`hasShell === true`) when onboarding
 * has not yet been completed, so browser previews and headless UI tests are
 * never blocked.
 *
 * @param {{ hasShell: boolean, storage?: Pick<Storage, "getItem"> | null }} opts
 * @returns {boolean}
 */
export function shouldAutoOpenOnboarding({ hasShell, storage }) {
  if (!hasShell) return false;
  try {
    return storage?.getItem(ONBOARDING_STORAGE_KEY) !== "1";
  } catch {
    return false;
  }
}

/**
 * Persist onboarding completion without throwing on restricted storage.
 * @param {Pick<Storage, "setItem"> | null | undefined} storage
 */
export function markOnboardingDone(storage) {
  try {
    storage?.setItem(ONBOARDING_STORAGE_KEY, "1");
  } catch {
    /* private/blocked storage */
  }
}

/**
 * Clear onboarding completion flag so setup runs again on next native launch.
 * @param {Pick<Storage, "removeItem"> | null | undefined} storage
 */
export function resetOnboardingStorage(storage) {
  try {
    storage?.removeItem(ONBOARDING_STORAGE_KEY);
  } catch {
    /* private/blocked storage */
  }
}

/**
 * Read a dotted key safely from a nested settings object.
 * @param {Record<string, any> | null | undefined} settings
 * @param {string} key
 * @returns {unknown}
 */
function readSetting(settings, key) {
  if (!settings || typeof settings !== "object") return undefined;
  return key.split(".").reduce((acc, part) => (acc && typeof acc === "object" ? acc[part] : undefined), /** @type {any} */ (settings));
}

/**
 * @typedef {Object} OnboardingDeps
 * @property {HTMLElement | null} root
 * @property {boolean} hasShell
 * @property {Storage | null} [storage]
 * @property {() => Promise<void> | void} openOverlay
 * @property {() => Promise<void> | void} closeOverlay
 * @property {(theme: string) => void} setTheme
 * @property {(translucency: string) => void} setTranslucency
 * @property {(density: string) => void} setDensity
 * @property {(mode: string) => void} setMode
 * @property {(cmd: Record<string, unknown>) => Promise<unknown> | void} dispatch
 * @property {() => Promise<void> | void} openRemote
 * @property {() => Promise<void> | void} openColab
 * @property {() => { theme?: string, translucency?: string, density?: string, mode?: string, provider?: string, model?: string, credential?: string }} [getInitialState]
 */

/**
 * Create and wire the `#onboarding-modal` setup wizard.
 * @param {OnboardingDeps} deps
 */
export function createOnboarding(deps) {
  const {
    root,
    storage = null,
    openOverlay,
    closeOverlay,
    setTheme,
    setTranslucency,
    setDensity,
    setMode,
    dispatch,
    openRemote,
    openColab,
    getInitialState,
  } = deps;

  let step = 0;
  let closingInternal = false;
  let selectedMode = "codex";

  /** @param {string} sel */
  const q = (sel) => (root ? root.querySelector(sel) : null);
  /** @param {string} sel */
  const qa = (sel) => (root ? [...root.querySelectorAll(sel)] : []);

  /**
   * Synchronize active state pills/cards from known state values.
   * @param {{ theme?: string, translucency?: string, density?: string, mode?: string, provider?: string, model?: string }} state
   */
  function syncSelections(state) {
    if (!root) return;
    if (state.theme) {
      qa("[data-onb-theme]").forEach((el) => {
        const active = el.getAttribute("data-onb-theme") === state.theme;
        el.classList.toggle("on", active);
        el.setAttribute("aria-pressed", String(active));
      });
    }
    if (state.translucency) {
      qa("[data-onb-translucency]").forEach((el) => {
        const active = el.getAttribute("data-onb-translucency") === state.translucency;
        el.classList.toggle("on", active);
        el.setAttribute("aria-pressed", String(active));
      });
    }
    if (state.density) {
      qa("[data-onb-density]").forEach((el) => {
        const active = el.getAttribute("data-onb-density") === state.density;
        el.classList.toggle("on", active);
        el.setAttribute("aria-pressed", String(active));
      });
    }
    if (state.provider) {
      qa("[data-onb-provider]").forEach((el) => {
        const active = el.getAttribute("data-onb-provider") === state.provider;
        el.classList.toggle("on", active);
        el.setAttribute("aria-pressed", String(active));
      });
    }
    if (typeof state.model === "string") {
      const input = /** @type {HTMLInputElement | null} */ (q("[data-onb-model]"));
      if (input && document.activeElement !== input) {
        input.value = state.model;
      }
    }
    if (state.mode) {
      selectedMode = state.mode;
      qa("[data-onb-mode]").forEach((el) => {
        const active = el.getAttribute("data-onb-mode") === state.mode;
        el.classList.toggle("on", active);
        el.setAttribute("aria-pressed", String(active));
      });
    }
  }

  /** @param {number} nextIndex */
  function renderStep(nextIndex) {
    step = clampStep(nextIndex);
    if (!root) return;

    qa("[data-onb-step]").forEach((btn) => {
      const idx = Number(btn.getAttribute("data-onb-step"));
      const active = idx === step;
      btn.classList.toggle("on", active);
      btn.classList.toggle("done", idx < step);
      btn.setAttribute("aria-current", active ? "step" : "false");
    });

    qa("[data-onb-panel]").forEach((panel) => {
      const idx = Number(panel.getAttribute("data-onb-panel"));
      /** @type {HTMLElement} */ (panel).hidden = idx !== step;
    });

    const counter = q("[data-onb-counter]");
    if (counter) counter.textContent = `Step ${step + 1} of ${ONBOARDING_STEPS.length}`;

    const backBtn = /** @type {HTMLButtonElement | null} */ (q("[data-onb-prev]"));
    if (backBtn) backBtn.disabled = step === 0;

    const nextBtn = /** @type {HTMLButtonElement | null} */ (q("[data-onb-next]"));
    if (nextBtn) {
      const isLast = step === ONBOARDING_STEPS.length - 1;
      nextBtn.textContent = isLast ? "Launch Proton" : "Continue";
      nextBtn.dataset.onbFinish = isLast ? "1" : "0";
    }
  }

  /**
   * Update live credential text displayed in the AI & Models onboarding step.
   * @param {string} text
   */
  function setAgentAuth(text) {
    const el = q("[data-onb-auth]");
    if (!el) return;
    const trimmed = (text || "").trim();
    el.textContent = trimmed || "Uses your existing CLI sign-in or environment key.";
  }

  /**
   * Sync onboarding controls with settings received from proton-core.
   * @param {Record<string, any> | null | undefined} settings
   */
  function syncFromSettings(settings) {
    if (!settings) return;
    const theme = typeof settings.theme === "string" ? settings.theme : undefined;
    const translucency = typeof settings.translucency === "string" ? settings.translucency : undefined;
    const densityRaw = readSetting(settings, "ui.density");
    const density = typeof densityRaw === "string" ? densityRaw : undefined;
    const providerRaw = readSetting(settings, "agent.provider");
    const provider = typeof providerRaw === "string" ? providerRaw : "claude";
    const modelRaw = readSetting(settings, "agent.model");
    const model = typeof modelRaw === "string" ? modelRaw : "";
    syncSelections({ theme, translucency, density, provider, model });
  }

  /**
   * Open the setup dialog at the specified step (defaults to 0).
   * @param {number} [stepIndex]
   */
  async function open(stepIndex = 0) {
    if (!root) return;
    root.hidden = false;
    const snapshot = getInitialState?.() ?? {};
    syncSelections({
      theme: snapshot.theme ?? (document.documentElement.dataset.theme || "antigravity-obsidian"),
      translucency: snapshot.translucency ?? (document.documentElement.dataset.translucency || "medium"),
      density: snapshot.density ?? (document.documentElement.dataset.density || "comfortable"),
      mode: snapshot.mode ?? (document.documentElement.dataset.mode || "codex"),
      provider: snapshot.provider ?? "claude",
      model: snapshot.model ?? "",
    });
    if (typeof snapshot.credential === "string") setAgentAuth(snapshot.credential);
    renderStep(stepIndex);
    await openOverlay();
  }

  /**
   * Close the setup dialog, optionally marking onboarding done.
   * @param {boolean} [markDone]
   */
  async function close(markDone = true) {
    if (closingInternal) return;
    closingInternal = true;
    try {
      if (markDone) markOnboardingDone(storage);
      await closeOverlay();
    } finally {
      closingInternal = false;
    }
  }

  function next() {
    if (step >= ONBOARDING_STEPS.length - 1) {
      const targetMode = selectedMode;
      void close(true).then(() => {
        if (targetMode && targetMode !== document.documentElement.dataset.mode) {
          setMode(targetMode);
        }
      });
      return;
    }
    renderStep(step + 1);
  }

  function prev() {
    renderStep(step - 1);
  }

  /** @param {number} index */
  function goTo(index) {
    renderStep(index);
  }

  function isDone() {
    try {
      return storage?.getItem(ONBOARDING_STORAGE_KEY) === "1";
    } catch {
      return false;
    }
  }

  if (root) {
    root.addEventListener("click", (e) => {
      const target = /** @type {HTMLElement | null} */ (e.target instanceof Element ? e.target : null);
      if (!target) return;

      const stepBtn = target.closest("[data-onb-step]");
      if (stepBtn) {
        renderStep(Number(stepBtn.getAttribute("data-onb-step")));
        return;
      }

      if (target.closest("[data-onb-next]")) {
        next();
        return;
      }

      if (target.closest("[data-onb-prev]")) {
        prev();
        return;
      }

      if (target.closest("[data-onb-skip]")) {
        void close(true);
        return;
      }

      const themeCard = target.closest("[data-onb-theme]");
      if (themeCard) {
        const theme = themeCard.getAttribute("data-onb-theme");
        if (theme) {
          setTheme(theme);
          syncSelections({ theme });
        }
        return;
      }

      const transBtn = target.closest("[data-onb-translucency]");
      if (transBtn) {
        const level = transBtn.getAttribute("data-onb-translucency");
        if (level) {
          setTranslucency(level);
          syncSelections({ translucency: level });
        }
        return;
      }

      const densityBtn = target.closest("[data-onb-density]");
      if (densityBtn) {
        const density = densityBtn.getAttribute("data-onb-density");
        if (density) {
          setDensity(density);
          syncSelections({ density });
        }
        return;
      }

      const provCard = target.closest("[data-onb-provider]");
      if (provCard) {
        const provider = provCard.getAttribute("data-onb-provider");
        if (provider) {
          syncSelections({ provider });
          void dispatch({ type: "setSetting", key: "agent.model", value: null });
          void dispatch({ type: "setSetting", key: "agent.provider", value: provider });
        }
        return;
      }

      const modeCard = target.closest("[data-onb-mode]");
      if (modeCard) {
        const mode = modeCard.getAttribute("data-onb-mode");
        if (mode) {
          syncSelections({ mode });
        }
        return;
      }

      const actionBtn = target.closest("[data-onb-action]");
      if (actionBtn) {
        const action = actionBtn.getAttribute("data-onb-action");
        void close(true).then(() => {
          if (action === "folder") return dispatch({ type: "openWorkspacePicker" });
          if (action === "remote") return openRemote();
          if (action === "colab") return openColab();
        });
      }
    });

    const modelInput = /** @type {HTMLInputElement | null} */ (q("[data-onb-model]"));
    if (modelInput) {
      modelInput.addEventListener("change", () => {
        const val = modelInput.value.trim();
        void dispatch({ type: "setSetting", key: "agent.model", value: val === "" ? null : val });
      });
    }

    root.addEventListener("keydown", (e) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLSelectElement) {
        return;
      }
      if (e.key === "ArrowRight") {
        const btn = document.activeElement?.closest?.("[data-onb-step]");
        if (btn) {
          e.preventDefault();
          next();
        }
      } else if (e.key === "ArrowLeft") {
        const btn = document.activeElement?.closest?.("[data-onb-step]");
        if (btn) {
          e.preventDefault();
          prev();
        }
      }
    });
  }

  return {
    open,
    close,
    next,
    prev,
    goTo,
    syncFromSettings,
    setAgentAuth,
    isDone,
  };
}
