import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { baseGateCheckIds, captureGateWorkspaceSnapshot } from "../impact.ts";
import {
  prepareFixtureActivation,
  publishFixtureReceipts,
  publishInitialFixtureReceipts,
  withImpactFixture,
  writeImpactFixture
} from "./impact-test-support.ts";

test("incremental Gate treats unknown paths and root configuration conservatively", async () => {
  await withImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    await writeImpactFixture(
      fixture.directory,
      "unknown-owner.bin",
      "unknown\n"
    );
    const unknown = await prepareFixtureActivation(fixture);
    assert.equal(unknown.activeCheckIds.length, baseGateCheckIds.length);
    assert.ok(
      unknown.decisions.every(({ fingerprint }) => fingerprint === null)
    );
    assert.deepEqual(await publishFixtureReceipts(fixture, unknown), {
      published: false,
      reason: "inputs-unclosed"
    });
    assert.equal(
      (await prepareFixtureActivation(fixture)).activeCheckIds.length,
      baseGateCheckIds.length
    );
    await fs.rm(path.join(fixture.directory, "unknown-owner.bin"));
    await writeImpactFixture(
      fixture.directory,
      "package.json",
      '{"private":false}\n'
    );
    assert.equal(
      (await prepareFixtureActivation(fixture)).activeCheckIds.length,
      baseGateCheckIds.length
    );
    await writeImpactFixture(
      fixture.directory,
      "tools/unreviewed-owner/input.ts",
      "export {};\n"
    );
    assert.ok(
      (await prepareFixtureActivation(fixture)).decisions.every(
        ({ fingerprint }) => fingerprint === null
      )
    );
  });
});

test("incremental Gate includes ignored fixtures and TS/MTS disk inputs", async () => {
  await withImpactFixture(async (fixture) => {
    await writeImpactFixture(
      fixture.directory,
      ".gitignore",
      ".log/\n*.fixture\n*.mts\n"
    );
    for (const input of [
      "tools/change-plan/tests/input.fixture",
      "tools/change-plan/src/input.mts",
      "tools/change-plan/tests/fixtures/node_modules/value.ts"
    ]) {
      await writeImpactFixture(fixture.directory, input, "original\n");
      await publishFixtureReceipts(
        fixture,
        await prepareFixtureActivation(fixture)
      );
      const before = await captureGateWorkspaceSnapshot(
        fixture.directory,
        fixture.captureDependencies
      );
      assert.ok(before.files.some(({ path: filePath }) => filePath === input));
      await writeImpactFixture(fixture.directory, input, "changed\n");
      const changed = await prepareFixtureActivation(fixture);
      assert.equal(
        changed.activeCheckIds.includes("test:change-plan:lifecycle-finalize"),
        !input.startsWith("scripts/"),
        input
      );
      if (input.endsWith(".mts"))
        assert.ok(changed.activeCheckIds.includes("script:typecheck"));
    }
  });
});

test("incremental Gate proves content across dirty clean commits deletion and path reintroduction", async () => {
  await withImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    const input = "tools/change-plan/src/value.ts";
    await writeImpactFixture(
      fixture.directory,
      input,
      "export const value = 2;\n"
    );
    const dirty = await prepareFixtureActivation(fixture);
    assert.ok(
      dirty.activeCheckIds.includes("test:change-plan:lifecycle-finalize")
    );
    await publishFixtureReceipts(fixture, dirty);
    for (const args of [
      ["add", "."],
      ["commit", "--quiet", "--message", "same content"]
    ]) {
      assert.equal(
        spawnSync("git", args, { cwd: fixture.directory }).status,
        0
      );
    }
    assert.deepEqual(
      (await prepareFixtureActivation(fixture)).activeCheckIds,
      []
    );
    await fs.rm(path.join(fixture.directory, input));
    const deleted = await prepareFixtureActivation(fixture);
    assert.ok(
      deleted.activeCheckIds.includes("test:change-plan:lifecycle-finalize")
    );
    assert.ok(
      deleted.kind === "incremental" &&
        deleted.snapshot.files.some(
          (file) => file.path === input && file.kind === "missing"
        )
    );
    await publishFixtureReceipts(fixture, deleted);
    await writeImpactFixture(
      fixture.directory,
      "tools/change-plan/src/renamed.ts",
      "export const value = 2;\n"
    );
    assert.ok(
      (await prepareFixtureActivation(fixture)).activeCheckIds.includes(
        "test:change-plan:lifecycle-finalize"
      )
    );
  });
});

test("incremental Gate refuses symlink proofs and escaping ancestor reads", async () => {
  await withImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    const link = path.join(
      fixture.directory,
      "tools/change-plan/tests/link.ts"
    );
    await fs.mkdir(path.dirname(link), { recursive: true });
    await fs.symlink("../src/value.ts", link);
    const linked = await prepareFixtureActivation(fixture);
    assert.ok(
      linked.decisions.every(({ fingerprint }) => fingerprint === null)
    );
    assert.deepEqual(await publishFixtureReceipts(fixture, linked), {
      published: false,
      reason: "inputs-unclosed"
    });
    await fs.rm(link);
    await fs.rename(
      path.join(fixture.directory, "tools/change-plan/src"),
      path.join(fixture.directory, "tools/change-plan/source")
    );
    await fs.symlink(
      "source",
      path.join(fixture.directory, "tools/change-plan/src")
    );
    const ancestor = await prepareFixtureActivation(fixture);
    assert.equal(ancestor.kind, "fallback");
    assert.ok(
      ancestor.kind === "fallback" &&
        ancestor.fallbackDetail.includes("symlink")
    );
  });
});
