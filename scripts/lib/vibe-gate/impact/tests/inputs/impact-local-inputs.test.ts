import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import {
  prepareFixtureActivation,
  publishFixtureReceipts,
  publishInitialFixtureReceipts,
  withDiskImpactFixture,
  writeImpactFixture
} from "../impact-test-support.ts";

test("incremental Gate tracks empty skill directories and resource kind changes", async () => {
  await withDiskImpactFixture(async (fixture) => {
    const changedLayout = async () => {
      const plan = await prepareFixtureActivation(fixture);
      assert.ok(plan.activeCheckIds.includes("script:validate"));
      assert.equal(
        (await publishFixtureReceipts(fixture, plan)).published,
        true
      );
    };
    await publishInitialFixtureReceipts(fixture);
    await fs.mkdir(path.join(fixture.directory, "skills/example"), {
      recursive: true
    });
    await changedLayout();
    await fs.rename(
      path.join(fixture.directory, "skills/example"),
      path.join(fixture.directory, "skills/renamed")
    );
    await changedLayout();
    const resource = path.join(fixture.directory, "skills/renamed/assets");
    await fs.mkdir(resource);
    await changedLayout();
    await fs.rmdir(resource);
    await fs.writeFile(resource, "not a directory\n");
    await changedLayout();
  });
});

test("incremental Gate rejects drift outside a narrowed consumer", async () => {
  await withDiskImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    const warm = await prepareFixtureActivation(fixture);
    assert.ok(!warm.activeCheckIds.includes("script:test:generated-file"));
    await writeImpactFixture(
      fixture.directory,
      "tools/shared/src/file-text-search/record-search-output.ts",
      "late change\n"
    );
    assert.deepEqual(await publishFixtureReceipts(fixture, warm), {
      published: false,
      reason: "workspace-drift"
    });
    assert.equal(
      (await prepareFixtureActivation(fixture)).decisions.find(
        ({ checkId }) => checkId === "script:test:generated-file"
      )?.action,
      "reuse"
    );
  });
});
