import assert from "node:assert/strict";
import test from "node:test";
import {
  outcomeFor,
  runDefinition,
  withTemporaryDirectory
} from "../vibe-check-test-support.ts";
import {
  assertMetricFiles,
  isolatedChecks,
  metricIds,
  selectedDefinition,
  writeFiles
} from "./vibe-check-code-test-support.ts";
test("an expected code scope with no maintained files never reports passing metrics", async () => {
  await withTemporaryDirectory(
    "gate-empty-code-metrics-",
    async (directory) => {
      await writeFiles(directory, ["tools/decision-records/src/unrelated.ts"]);
      const definition = selectedDefinition(["task-graph"]);
      assertMetricFiles(definition, directory, []);
      const result = await runDefinition(
        isolatedChecks(definition, metricIds),
        directory,
        ["gate-tool:task-graph"]
      );
      assert.equal(result.aggregate, "failed");
      for (const id of metricIds) {
        const outcome = outcomeFor(result, id);
        assert.equal(outcome.status, "not-applicable", id);
        assert.deepEqual(
          outcome.status === "not-applicable" ? outcome.reason : null,
          { code: "no-eligible-input" },
          id
        );
      }
    }
  );
});
