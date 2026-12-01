import assert from "node:assert/strict";
import test from "node:test";
import {
  observeFixtureInputChange,
  prepareFixtureInputBaseline,
  withImpactFixture
} from "./impact-test-support.ts";

test("incremental Gate selects write and canonical consumer tests for their leaves", async () => {
  await withImpactFixture(async (fixture) => {
    const inputs = [
      [
        "tools/shared/tests/version-control/blob/version-control-blob-write.test.ts",
        "script:test:version-control"
      ],
      [
        "tools/shared/tests/version-control/blob/version-control-blob-write-failure.test.ts",
        "script:test:version-control"
      ],
      [
        "tools/shared/tests/version-control/blob/version-control-blob-write-support.ts",
        "script:test:version-control"
      ],
      [
        "tools/index-runtime/tests/storage/canonical-eligibility.test.ts",
        "script:test:index-runtime"
      ],
      [
        "scripts/lib/vibe-gate/impact/tests/impact-write-canonical-inputs.test.ts",
        "script:test:check"
      ]
    ] as const;
    await prepareFixtureInputBaseline(
      fixture,
      inputs.map(([input]) => input)
    );
    for (const [input, checkId] of inputs) {
      await observeFixtureInputChange(fixture, input, (plan) => {
        assert.equal(plan.kind, "incremental");
        assert.deepEqual(plan.snapshot.unclassifiedPaths, []);
        assert.ok(plan.activeCheckIds.includes(checkId), input);
      });
    }
  });
});
