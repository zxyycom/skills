import assert from "node:assert/strict";
import test from "node:test";
import fs from "node:fs/promises";
import path from "node:path";
import { defineCheck, defineConfig } from "@zxyycom/vibe-check";
import {
  semanticGateChecks,
  createSemanticGateCheck
} from "../../../checks/semantic.ts";
import { createPackageScriptCheck } from "../../../checks/package-script.ts";
import {
  runDefinition,
  outcomeFor,
  withTemporaryDirectory
} from "../../../../../tests/gate/vibe-check-test-support.ts";
import {
  prepareFixtureActivation,
  publishFixtureReceipts,
  withImpactFixture,
  writeImpactFixture
} from "../impact-test-support.ts";

test("catalog proof retains leaf removal but ignores unread helper content", async () => {
  await withImpactFixture(async (fixture) => {
    const leaf = "tools/novel-cards/tests/model.test.ts";
    const helper = "tools/novel-cards/tests/support.ts";
    await writeImpactFixture(fixture.directory, leaf, "export {};\n");
    await writeImpactFixture(fixture.directory, helper, "export {};\n");
    const baseline = await prepareFixtureActivation(fixture);
    assert.equal(
      (await publishFixtureReceipts(fixture, baseline)).published,
      true
    );

    await writeImpactFixture(
      fixture.directory,
      helper,
      "export const value = 1;\n"
    );
    const helperChanged = await prepareFixtureActivation(fixture);
    assert.equal(
      helperChanged.decisions.find(
        ({ checkId }) => checkId === "script:test:check"
      )?.action,
      "reuse"
    );
    await fs.rm(path.join(fixture.directory, leaf));
    const removed = await prepareFixtureActivation(fixture);
    assert.equal(
      removed.decisions.find(({ checkId }) => checkId === "script:test:check")
        ?.action,
      "execute"
    );
  });
});

test("generated consumers cannot execute before the unified generation provider passes", async () => {
  await withTemporaryDirectory(
    "gate-generated-prerequisite-",
    async (directory) => {
      const consumerIds = [
        "test:test-evidence:public-boundary",
        "test:lightweight-judgment:request-and-response"
      ];
      const consumers = semanticGateChecks
        .filter(({ checkId }) => consumerIds.includes(checkId))
        .map((check) => createSemanticGateCheck(check));
      const result = await runDefinition(
        defineConfig({
          checks: [
            defineCheck({
              checkId: "script:check:skill-updaters",
              displayName: "rejected generation",
              execute: () => ({ status: "failed", data: {} })
            }),
            ...consumers,
            createPackageScriptCheck("test:skill-validator")
          ]
        }),
        directory
      );
      assert.equal(result.aggregate, "failed");
      for (const checkId of [...consumerIds, "script:test:skill-validator"]) {
        const outcome = outcomeFor(result, checkId);
        assert.equal(outcome.status, "unavailable", checkId);
        assert.equal(
          result.checkDurations.find((duration) => duration.checkId === checkId)
            ?.durationMs,
          null,
          checkId
        );
      }
    }
  );
});
