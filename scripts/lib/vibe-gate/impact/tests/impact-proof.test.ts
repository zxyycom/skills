import assert from "node:assert/strict";
import fs from "node:fs/promises";
import test from "node:test";
import {
  readReceiptManifest,
  writeReceiptManifest
} from "../impact-receipts.ts";
import { baseGateCheckIds, publishGateReceipts } from "../impact.ts";
import {
  prepareFixtureActivation,
  publishInitialFixtureReceipts,
  publishFixtureReceipts,
  withDiskImpactFixture
} from "./impact-test-support.ts";

test("incremental Gate reuses only exact successful receipts", async () => {
  await withDiskImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    const warm = await prepareFixtureActivation(fixture);
    assert.deepEqual(warm.activeCheckIds, []);
    assert.deepEqual(
      warm.decisions
        .filter(({ action }) => action === "reuse")
        .map(({ checkId }) => checkId)
        .sort(),
      [...baseGateCheckIds].sort()
    );
    const { manifest } = await readReceiptManifest(fixture.cacheDirectory);
    assert.ok(manifest);
    await writeReceiptManifest(
      fixture.cacheDirectory,
      manifest.receipts.filter(({ checkId }) => checkId !== "script:typecheck")
    );
    // A shared tool activates every subscriber, even an exact-proof subscriber.
    const sharedTrigger = await prepareFixtureActivation(fixture);
    assert.deepEqual(sharedTrigger.activeToolIds, ["typescript-program"]);
    assert.deepEqual(sharedTrigger.activeCheckIds, [
      "script:typecheck",
      "script:lint"
    ]);
    assert.equal(
      sharedTrigger.decisions.find(({ checkId }) => checkId === "script:lint")
        ?.reason,
      "tool-triggered"
    );
  });
});

test("incremental Gate publishes nothing when the final Run did not succeed", async () => {
  await withDiskImpactFixture(async (fixture) => {
    const plan = await prepareFixtureActivation(fixture);
    const result = await publishGateReceipts(
      plan,
      { runSucceeded: false, passedCheckIds: fixture.passedCheckIds },
      fixture.directory,
      fixture.captureDependencies
    );
    assert.deepEqual(result, { published: false, reason: "check-not-passed" });
    await assert.rejects(fs.stat(fixture.cacheDirectory), { code: "ENOENT" });
  });
});

test("incremental Gate rejects extra or stale tool components despite an exact Check fingerprint", async () => {
  await withDiskImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    const { manifest } = await readReceiptManifest(fixture.cacheDirectory);
    assert.ok(manifest);
    const original = manifest.receipts.find(
      ({ checkId }) => checkId === "script:typecheck"
    );
    assert.ok(original);
    const components: readonly Readonly<{
      label: string;
      toolFingerprints: Readonly<Record<string, string>>;
    }>[] = [
      {
        label: "extra component",
        toolFingerprints: {
          ...original.toolFingerprints,
          unrelated: "0".repeat(64)
        }
      },
      {
        label: "stale component",
        toolFingerprints: { "typescript-program": "0".repeat(64) }
      }
    ];
    for (const { label, toolFingerprints } of components) {
      await writeReceiptManifest(
        fixture.cacheDirectory,
        manifest.receipts.map((receipt) =>
          receipt.checkId === original.checkId
            ? { ...receipt, toolFingerprints }
            : receipt
        )
      );
      const plan = await prepareFixtureActivation(fixture);
      assert.equal(plan.kind, "incremental", label);
      assert.equal(
        plan.decisions.find(({ checkId }) => checkId === original.checkId)
          ?.reason,
        "inputs-changed",
        label
      );
      assert.ok(plan.activeToolIds.includes("typescript-program"), label);
    }
  });
});

test("incremental Gate records generated prerequisites as execution and requires their passed outcome", async () => {
  await withDiskImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    const { manifest } = await readReceiptManifest(fixture.cacheDirectory);
    assert.ok(manifest);
    await writeReceiptManifest(
      fixture.cacheDirectory,
      manifest.receipts.filter(
        ({ checkId }) => checkId !== "test:novel-cards:card-and-query-contract"
      )
    );
    const plan = await prepareFixtureActivation(fixture);
    assert.deepEqual(plan.activeToolIds, ["novel-cards"]);
    assert.deepEqual(plan.activeCheckIds, [
      "script:check:skill-updaters",
      "test:novel-cards:card-and-query-contract"
    ]);
    assert.equal(
      plan.decisions.find(
        ({ checkId }) => checkId === "script:check:skill-updaters"
      )?.reason,
      "prerequisite-triggered"
    );
    assert.deepEqual(
      await publishFixtureReceipts(
        fixture,
        plan,
        new Set(["test:novel-cards:card-and-query-contract"])
      ),
      {
        published: false,
        reason: "check-not-passed"
      }
    );
    assert.equal((await publishFixtureReceipts(fixture, plan)).published, true);
  });
});
