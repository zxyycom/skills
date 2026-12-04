import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { createGateDefinition } from "../../../definition.ts";
import { baseGateCheckIds, prepareGateActivation } from "../../impact.ts";
import {
  prepareFixtureActivation,
  publishFixtureReceipts,
  withDiskImpactFixture,
  writeImpactFixture
} from "../impact-test-support.ts";

test("incremental Gate refuses invalid Git paths and exhausted input budgets", async () => {
  await withDiskImpactFixture(async (fixture) => {
    for (const [output, diagnostic] of [
      [Buffer.from("../outside\0"), /outside the Gate workspace/u],
      [Buffer.from([255, 0]), /not valid UTF-8/u],
      [
        Buffer.from(
          Array.from({ length: 20_001 }, (_, i) => `tools/file-${i}.ts`).join(
            "\0"
          )
        ),
        /file count exceeded/u
      ]
    ] as const) {
      const plan = await prepareFixtureActivation(fixture, {
        ...fixture.captureDependencies,
        async captureCommand(command, args, cwd) {
          return command === "git" && args[0] === "ls-files"
            ? output
            : await fixture.captureDependencies.captureCommand(
                command,
                args,
                cwd
              );
        }
      });
      assert.equal(plan.kind, "fallback");
      assert.match(plan.fallbackDetail, diagnostic);
      assert.equal(plan.activeCheckIds.length, baseGateCheckIds.length);
    }
    const huge = "tools/change-plan/tests/oversized.fixture";
    await writeImpactFixture(fixture.directory, huge, "");
    await fs.truncate(path.join(fixture.directory, huge), 536_870_913);
    const exceeded = await prepareFixtureActivation(fixture);
    assert.equal(exceeded.kind, "fallback");
    assert.match(exceeded.fallbackDetail, /byte count exceeded/u);
  });
});

test("release full execution does not acquire or publish project input proofs", async () => {
  await withDiskImpactFixture(async (fixture) => {
    let probeCalls = 0;
    const plan = await prepareGateActivation({
      release: true,
      workspaceRoot: fixture.directory,
      cacheDirectory: fixture.cacheDirectory,
      captureDependencies: {
        async captureCommand() {
          probeCalls += 1;
          throw new Error("release must not probe receipts");
        }
      }
    });
    assert.equal(plan.kind, "release");
    assert.equal(plan.snapshot, null);
    assert.equal(probeCalls, 0);
    assert.deepEqual(
      [...plan.activeCheckIds].sort(),
      createGateDefinition(["release"])
        .checks.map(({ checkId }) => checkId)
        .sort()
    );
    assert.deepEqual(await publishFixtureReceipts(fixture, plan), {
      published: false,
      reason: "not-incremental"
    });
    await assert.rejects(fs.stat(fixture.cacheDirectory), { code: "ENOENT" });
  });
});
