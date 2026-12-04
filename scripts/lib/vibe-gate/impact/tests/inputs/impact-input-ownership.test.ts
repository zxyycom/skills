import assert from "node:assert/strict";
import test from "node:test";
import {
  prepareFixtureActivation,
  publishInitialFixtureReceipts,
  withImpactFixture,
  writeImpactFixture
} from "../impact-test-support.ts";

test("incremental Gate invalidates the Cargo receipt for ignored Rust test input", async () => {
  await withImpactFixture(async (fixture) => {
    const input = "tools/record-cli/tests/fixtures/local.fixture";
    await writeImpactFixture(
      fixture.directory,
      ".gitignore",
      ".log/\n*.fixture\n"
    );
    await writeImpactFixture(fixture.directory, input, "original\n");
    await publishInitialFixtureReceipts(fixture);
    await writeImpactFixture(fixture.directory, input, "modified\n");

    const plan = await prepareFixtureActivation(fixture);
    assert.equal(plan.kind, "incremental");
    assert.deepEqual(plan.snapshot.unclassifiedPaths, []);
    assert.equal(
      plan.decisions.find(({ checkId }) => checkId === "test:record-rust:cargo")
        ?.action,
      "execute"
    );
  });
});
