import assert from "node:assert/strict";
import test from "node:test";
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
