import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { readReceiptManifest } from "../impact-receipts.ts";
import { toolchainFingerprint } from "../impact-toolchain.ts";
import { baseGateCheckIds } from "../impact.ts";
import {
  prepareFixtureActivation,
  publishFixtureReceipts,
  publishInitialFixtureReceipts,
  withDiskImpactFixture
} from "./impact-test-support.ts";

test("incremental Gate fingerprints environment and toolchain identity", async () => {
  const fingerprint = (setting: string, bookkeeping: string, bun: string) =>
    toolchainFingerprint(process.cwd(), {
      environment: { GATE_FIXTURE: setting, _: bookkeeping },
      captureCommand: (command, args) =>
        Promise.resolve(
          Buffer.from(
            command === "bun" && args[0] === "--version"
              ? bun
              : JSON.stringify([command, args])
          )
        )
    });
  const baseline = await fingerprint("initial", "first-parent", "bun-one");
  assert.equal(
    await fingerprint("initial", "second-parent", "bun-one"),
    baseline
  );
  assert.notEqual(
    await fingerprint("changed", "first-parent", "bun-one"),
    baseline
  );
  assert.notEqual(
    await fingerprint("initial", "first-parent", "bun-two"),
    baseline
  );
  await withDiskImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    const changed = await prepareFixtureActivation(fixture, {
      ...fixture.captureDependencies,
      environment: { GATE_FIXTURE: "changed" }
    });
    assert.equal(changed.kind, "incremental");
    assert.equal(changed.activeCheckIds.length, baseGateCheckIds.length);
    assert.ok(
      changed.decisions.every(({ reason }) => reason === "inputs-changed")
    );
  });
});

test("incremental Gate falls back when the toolchain snapshot is unavailable", async () => {
  await withDiskImpactFixture(async (fixture) => {
    const unavailable = await prepareFixtureActivation(fixture, {
      ...fixture.captureDependencies,
      async captureCommand(command, arguments_, cwd) {
        if (command === "scc") throw new Error("scc probe failed");
        return await fixture.captureDependencies.captureCommand(
          command,
          arguments_,
          cwd
        );
      }
    });
    assert.equal(unavailable.kind, "fallback");
    assert.match(unavailable.fallbackDetail, /scc probe failed/u);
    assert.equal(unavailable.activeCheckIds.length, baseGateCheckIds.length);
  });
});

test("incremental Gate declines receipts in an incompatible manifest", async () => {
  await withDiskImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    const { manifest } = await readReceiptManifest(fixture.cacheDirectory);
    assert.ok(manifest);
    await fs.writeFile(
      path.join(fixture.cacheDirectory, "receipts.json"),
      JSON.stringify({
        ...manifest,
        formatVersion: "incompatible"
      })
    );
    const corrupt = await prepareFixtureActivation(fixture);
    assert.equal(corrupt.activeCheckIds.length, baseGateCheckIds.length);
    assert.ok(
      corrupt.decisions.every(({ reason }) => reason === "cache-invalid")
    );
  });
});

test("incremental Gate refuses publication when recapture or cache writing fails", async () => {
  await withDiskImpactFixture(async (fixture) => {
    const plan = await prepareFixtureActivation(fixture);
    const unavailableFinalSnapshot = await publishFixtureReceipts(
      fixture,
      plan,
      fixture.passedCheckIds,
      {
        ...fixture.captureDependencies,
        async captureCommand(command, arguments_, cwd) {
          if (command === "scc") throw new Error("final scc probe failed");
          return await fixture.captureDependencies.captureCommand(
            command,
            arguments_,
            cwd
          );
        }
      }
    );
    assert.equal(unavailableFinalSnapshot.published, false);
    assert.equal(unavailableFinalSnapshot.reason, "snapshot-unavailable");
    assert.match(unavailableFinalSnapshot.detail, /final scc probe failed/u);
    await assert.rejects(fs.stat(fixture.cacheDirectory), { code: "ENOENT" });
    await fs.mkdir(path.dirname(fixture.cacheDirectory), { recursive: true });
    await fs.writeFile(fixture.cacheDirectory, "occupied\n");
    const unavailablePublication = await publishFixtureReceipts(fixture, plan);
    assert.equal(unavailablePublication.published, false);
    assert.equal(unavailablePublication.reason, "publication-failed");
    assert.match(unavailablePublication.detail, /EEXIST|ENOTDIR/u);
    assert.equal(
      await fs.readFile(fixture.cacheDirectory, "utf8"),
      "occupied\n"
    );
  });
});
