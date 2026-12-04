import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { runGit } from "../../../../tests/gate/vibe-check-test-support.ts";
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
    assert.equal(unknown.activeCheckIds.length, baseGateCheckIds.length);
    assert.ok(
      unknown.decisions.every(({ fingerprint }) => fingerprint === null)
    );
    assert.deepEqual(await publishFixtureReceipts(fixture, unknown), {
      published: false,
      reason: "inputs-unclosed"
    });
    await fs.rm(path.join(fixture.directory, "unknown-owner.bin"));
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
    const before = await prepareFixtureActivation(fixture);
    assert.equal(before.kind, "incremental");
    assert.ok(
      before.snapshot.files.some(
        ({ path: filePath }) => filePath === dependency
      )
    );
    assert.equal(
      (await publishFixtureReceipts(fixture, before)).published,
      true
    );
    await writeImpactFixture(fixture.directory, mts, "changed\n");
    const changed = await prepareFixtureActivation(fixture);
    assert.ok(changed.activeCheckIds.includes("script:typecheck"));
  });
});

test("incremental Gate proves content across dirty clean commits deletion and path reintroduction", async () => {
  await withImpactFixture(async (fixture) => {
    const input = "tools/change-plan/src/value.ts";
    runGit(fixture.directory, ["add", "."]);
    await publishInitialFixtureReceipts(fixture);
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
    runGit(fixture.directory, ["add", input]);
    runGit(fixture.directory, [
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
    // Git must still enumerate this child after its parent is replaced by a link.
    runGit(fixture.directory, ["add", "tools/change-plan/src/value.ts"]);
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
