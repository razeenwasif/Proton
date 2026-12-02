import test from "node:test";
import assert from "node:assert/strict";
import {
  ONBOARDING_STEPS,
  ONBOARDING_STORAGE_KEY,
  clampStep,
  markOnboardingDone,
  resetOnboardingStorage,
  shouldAutoOpenOnboarding,
} from "../../ui/onboarding.js";

function memoryStorage(initial = {}) {
  const map = new Map(Object.entries(initial));
  return {
    getItem(k) {
      return map.has(k) ? map.get(k) : null;
    },
    setItem(k, v) {
      map.set(k, String(v));
    },
    removeItem(k) {
      map.delete(k);
    },
  };
}

test("shouldAutoOpenOnboarding never opens outside native shell", () => {
  const storage = memoryStorage();
  assert.equal(shouldAutoOpenOnboarding({ hasShell: false, storage }), false);
});

test("shouldAutoOpenOnboarding opens in native shell until marked done", () => {
  const storage = memoryStorage();
  assert.equal(shouldAutoOpenOnboarding({ hasShell: true, storage }), true);

  markOnboardingDone(storage);
  assert.equal(storage.getItem(ONBOARDING_STORAGE_KEY), "1");
  assert.equal(shouldAutoOpenOnboarding({ hasShell: true, storage }), false);

  resetOnboardingStorage(storage);
  assert.equal(shouldAutoOpenOnboarding({ hasShell: true, storage }), true);
});

test("shouldAutoOpenOnboarding tolerates throwing storage", () => {
  const broken = {
    getItem() {
      throw new Error("denied");
    },
    setItem() {
      throw new Error("denied");
    },
    removeItem() {
      throw new Error("denied");
    },
  };
  assert.equal(shouldAutoOpenOnboarding({ hasShell: true, storage: broken }), false);
  assert.doesNotThrow(() => markOnboardingDone(broken));
  assert.doesNotThrow(() => resetOnboardingStorage(broken));
});

test("clampStep bounds step indices to ONBOARDING_STEPS", () => {
  assert.equal(clampStep(-5), 0);
  assert.equal(clampStep(0), 0);
  assert.equal(clampStep(2.9), 2);
  assert.equal(clampStep(99), ONBOARDING_STEPS.length - 1);
  assert.equal(clampStep(Number.NaN), 0);
});
