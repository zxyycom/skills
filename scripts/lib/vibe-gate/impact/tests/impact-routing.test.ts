import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { withTemporaryDirectory } from "../../../../tests/gate/vibe-check-test-support.ts";
import { baseGateCheckIds } from "../impact.ts";
import {
  prepareFixtureActivation,
  publishFixtureReceipts,
  publishInitialFixtureReceipts,
  withImpactFixture,
  writeImpactFixture
} from "./impact-test-support.ts";

test("incremental Gate refuses proofs for unknown input owners", async () => {
  await withImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    await writeImpactFixture(
      fixture.directory,
      "unknown-owner.bin",
      "unknown\n"
    );
    const unknown = await prepareFixtureActivation(fixture);
    assert.equal(unknown.kind, "incremental");
    assert.deepEqual(unknown.snapshot.unclassifiedPaths, ["unknown-owner.bin"]);
    assert.equal(unknown.activeCheckIds.length, baseGateCheckIds.length);
    assert.ok(
      unknown.decisions.every(({ fingerprint }) => fingerprint === null)
    );
    assert.deepEqual(await publishFixtureReceipts(fixture, unknown), {
      published: false,
      reason: "inputs-unclosed"
    });
    await fs.rm(path.join(fixture.directory, "unknown-owner.bin"));
    const unownedTool = "tools/unreviewed-owner/input.ts";
    await writeImpactFixture(fixture.directory, unownedTool, "export {};\n");
    const routed = await prepareFixtureActivation(fixture);
    assert.equal(routed.kind, "incremental");
    assert.ok(routed.snapshot.unclassifiedPaths.includes(unownedTool));
    assert.ok(!routed.snapshot.unclassifiedPaths.includes("unknown-owner.bin"));
    assert.ok(
      routed.decisions.every(({ fingerprint }) => fingerprint === null)
    );
  });
});

test("incremental Gate captures ignored MTS and nested dependency fixtures", async () => {
  await withImpactFixture(async (fixture) => {
    await writeImpactFixture(
      fixture.directory,
      ".gitignore",
      ".log/\n*.mts\nnode_modules/\n"
    );
    const mts = "tools/change-plan/src/input.mts";
    const dependency = "tools/change-plan/tests/fixtures/node_modules/value.ts";
    for (const input of [mts, dependency]) {
      await writeImpactFixture(fixture.directory, input, "original\n");
    }
    assert.deepEqual(
      fixture
        .git(["check-ignore", "--", mts, dependency])
        .trim()
        .split(/\r?\n/u),
      [mts, dependency]
    );
    const before = await prepareFixtureActivation(fixture);
    assert.equal(before.kind, "incremental");
    for (const input of [mts, dependency]) {
      assert.equal(
        before.snapshot.files.find(({ path }) => path === input)?.kind,
        "file",
        input
      );
    }
    assert.equal(
      (await publishFixtureReceipts(fixture, before)).published,
      true
    );
    await writeImpactFixture(fixture.directory, mts, "changed\n");
    const changed = await prepareFixtureActivation(fixture);
    assert.equal(changed.kind, "incremental");
    assert.equal(
      changed.decisions.find(({ checkId }) => checkId === "script:typecheck")
        ?.reason,
      "inputs-changed"
    );
  });
});

test("incremental Gate proves content across dirty clean commits deletion and path reintroduction", async () => {
  await withImpactFixture(async (fixture) => {
    const input = "tools/change-plan/src/value.ts";
    const checkId = "test:change-plan:lifecycle-finalize";
    fixture.git(["add", "."]);
    await publishInitialFixtureReceipts(fixture);
    await writeImpactFixture(
      fixture.directory,
      input,
      "export const value = 2;\n"
    );
    const dirty = await prepareFixtureActivation(fixture);
    assert.match(
      fixture.git(["diff", "--name-only", "--", input]),
      /value\.ts/u
    );
    assert.equal(dirty.kind, "incremental");
    assert.equal(
      dirty.decisions.find((decision) => decision.checkId === checkId)?.reason,
      "inputs-changed"
    );
    assert.equal(
      (await publishFixtureReceipts(fixture, dirty)).published,
      true
    );
    fixture.git(["add", "--", input]);
    fixture.git([
      "-c",
      "user.name=Skills Test",
      "-c",
      "user.email=skills@example.test",
      "-c",
      "commit.gpgSign=false",
      "-c",
      "core.hooksPath=.git/fixture-no-hooks",
      "commit",
      "--quiet",
      "--message",
      "same content"
    ]);
    assert.equal(fixture.git(["status", "--porcelain"]), "");
    const clean = await prepareFixtureActivation(fixture);
    assert.equal(clean.kind, "incremental");
    assert.deepEqual(clean.activeCheckIds, []);
    await fs.rm(path.join(fixture.directory, input));
    const deleted = await prepareFixtureActivation(fixture);
    assert.equal(deleted.kind, "incremental");
    assert.equal(
      deleted.decisions.find((decision) => decision.checkId === checkId)
        ?.reason,
      "inputs-changed"
    );
    assert.equal(
      deleted.snapshot.files.find(({ path }) => path === input)?.kind,
      "missing"
    );
    assert.equal(
      (await publishFixtureReceipts(fixture, deleted)).published,
      true
    );
    await writeImpactFixture(
      fixture.directory,
      "tools/change-plan/src/renamed.ts",
      "export const value = 2;\n"
    );
    const moved = await prepareFixtureActivation(fixture);
    assert.equal(moved.kind, "incremental");
    assert.equal(
      moved.decisions.find((decision) => decision.checkId === checkId)?.reason,
      "inputs-changed"
    );
  });
});

test("incremental Gate refuses symlink proofs and escaping ancestor reads", async () => {
  await withImpactFixture(async (fixture) => {
    const link = path.join(
      fixture.directory,
      "tools/change-plan/tests/link.ts"
    );
    await fs.mkdir(path.dirname(link), { recursive: true });
    await fs.symlink("../src/value.ts", link);
    const linked = await prepareFixtureActivation(fixture);
    assert.equal(linked.kind, "incremental");
    assert.deepEqual(linked.snapshot.unclassifiedPaths, [
      "tools/change-plan/tests/link.ts"
    ]);
    assert.ok(
      linked.decisions.every(({ fingerprint }) => fingerprint === null)
    );
    assert.deepEqual(await publishFixtureReceipts(fixture, linked), {
      published: false,
      reason: "inputs-unclosed"
    });
    await fs.rm(link);
    // Git must still enumerate this child after its parent is replaced by a link.
    fixture.git(["add", "--", "tools/change-plan/src/value.ts"]);
    await withTemporaryDirectory(
      "skills-gate-external-input-",
      async (outside) => {
        const src = path.join(fixture.directory, "tools/change-plan/src");
        const external = path.join(outside, "source");
        await fs.rename(src, external);
        await fs.symlink(external, src, "dir");
        try {
          const ancestor = await prepareFixtureActivation(fixture);
          assert.equal(ancestor.kind, "fallback");
          assert.match(
            ancestor.fallbackDetail,
            /traverses a symlink: tools\/change-plan\/src\/value\.ts/u
          );
        } finally {
          await fs.unlink(src);
        }
      }
    );
  });
});
