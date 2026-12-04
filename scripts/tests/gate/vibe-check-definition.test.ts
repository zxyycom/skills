import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";
import { defineCheck } from "@zxyycom/vibe-check";
import {
  createGateDefinition,
  gateEnvironmentCheckId
} from "../../lib/vibe-gate.ts";
import { expectedReleaseOnlyCheckIds } from "./vibe-check-catalog-fixture.ts";
import {
  createReleaseTestDefinition,
  outcomeFor,
  runDefinition,
  withTemporaryDirectory
} from "./vibe-check-test-support.ts";

test("release Definition requires the complete quality catalog before authorization and packing", () => {
  const { checks } = createGateDefinition(["release"]);
  const [prepare, version, pack] = expectedReleaseOnlyCheckIds;
  for (const id of expectedReleaseOnlyCheckIds) {
    assert.deepEqual(
      checks.find(({ checkId }) => checkId === id)?.enabledByFlags,
      { when: "release", propagateDependsOn: true },
      id
    );
  }
  assert.deepEqual(
    checks.find(({ checkId }) => checkId === prepare)?.dependsOn,
    [gateEnvironmentCheckId]
  );
  const requiredQualityIds = checks
    .map(({ checkId }) => checkId)
    .filter(
      (checkId) => !expectedReleaseOnlyCheckIds.some((id) => id === checkId)
    );
  const authorizationDependencies = checks.find(
    ({ checkId }) => checkId === version
  )?.dependsOn;
  assert.ok(Array.isArray(authorizationDependencies));
  const actual: readonly unknown[] = authorizationDependencies;
  const expected = new Set([...requiredQualityIds, prepare]);
  assert.equal(actual.length, expected.size);
  assert.deepEqual(new Set(actual), expected);
  assert.deepEqual(checks.find(({ checkId }) => checkId === pack)?.dependsOn, [
    gateEnvironmentCheckId,
    version
  ]);
});

test("a failed quality Check blocks release authorization and packing", async () => {
  await withTemporaryDirectory(
    "gate-release-quality-failure-",
    async (directory) => {
      let packCalls = 0;
      const definition = createReleaseTestDefinition({
        schedulingStateDirectory: path.join(directory, "scheduler"),
        prepareRelease: async () => ({
          baseline: { revision: "fixture", skills: {} },
          baselineRef: "HEAD",
          currentPackage: { aggregateHash: "fixture", versions: {} },
          snapshot: { filesBySkill: new Map(), skills: [] },
          versionIssues: []
        }),
        packRelease: async () => {
          packCalls += 1;
        }
      });
      const quality = "script:typecheck";
      const result = await runDefinition(
        {
          ...definition,
          checks: definition.checks.map((check) =>
            check.checkId === quality
              ? defineCheck({
                  checkId: check.checkId,
                  displayName: check.displayName,
                  ...(check.dependsOn === undefined
                    ? {}
                    : { dependsOn: check.dependsOn }),
                  execute: () => ({ status: "failed", data: {} })
                })
              : check
          )
        },
        directory,
        ["release"]
      );
      assert.equal(result.aggregate, "failed");
      assert.equal(
        outcomeFor(result, "release:skill-prepare").status,
        "passed"
      );
      assert.equal(outcomeFor(result, quality).status, "failed");
      assert.equal(
        outcomeFor(result, "release:skill-version").status,
        "unavailable"
      );
      assert.equal(outcomeFor(result, "pack:skills").status, "unavailable");
      assert.equal(packCalls, 0);
    }
  );
});
