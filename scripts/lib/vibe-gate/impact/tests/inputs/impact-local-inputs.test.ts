import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import {
  prepareFixtureActivation,
  publishFixtureReceipts,
  withImpactFixture,
  writeImpactFixture
} from "../impact-test-support.ts";

test("incremental Gate retains layout additions deletions renames and resource kind changes", async () => {
  await withImpactFixture(async (fixture) => {
    const changedLayout = async () => {
      const plan = await prepareFixtureActivation(fixture);
      assert.ok(plan.activeCheckIds.includes("script:validate"));
      assert.equal(
        (await publishFixtureReceipts(fixture, plan)).published,
        true
      );
    };
    await publishFixtureReceipts(
      fixture,
      await prepareFixtureActivation(fixture)
    );
    await writeImpactFixture(
      fixture.directory,
      "skills/example/SKILL.md",
      "entry\n"
    );
    await changedLayout();
    await fs.rm(path.join(fixture.directory, "skills/example/SKILL.md"));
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
    await fs.rm(resource);
    await changedLayout();
    for (const forbidden of ["skill-package.hash", "skill-package-lock.json"]) {
      await writeImpactFixture(
        fixture.directory,
        forbidden,
        "forbidden state\n"
      );
      await changedLayout();
      await fs.rm(path.join(fixture.directory, forbidden));
      await changedLayout();
    }
  });
});

test("incremental Gate captures ignored local inputs and rejects drift outside a narrowed consumer", async () => {
  await withImpactFixture(async (fixture) => {
    await writeImpactFixture(
      fixture.directory,
      ".gitignore",
      ".log/\n*.test.ts\n"
    );
    const local = "scripts/lib/generation/generated-file.test.ts";
    await writeImpactFixture(fixture.directory, local, "initial test\n");
    await publishFixtureReceipts(
      fixture,
      await prepareFixtureActivation(fixture)
    );
    await fs.rm(path.join(fixture.directory, local));
    const removed = await prepareFixtureActivation(fixture);
    assert.ok(removed.activeCheckIds.includes("script:test:generated-file"));
    await publishFixtureReceipts(fixture, removed);
    await writeImpactFixture(fixture.directory, local, "new ignored test\n");
    const added = await prepareFixtureActivation(fixture);
    assert.ok(added.activeCheckIds.includes("script:test:generated-file"));
    await publishFixtureReceipts(fixture, added);
    await fs.mkdir(
      path.join(fixture.directory, "scripts/lib/generation/runtime"),
      {
        recursive: true
      }
    );
    await fs.rename(
      path.join(fixture.directory, local),
      path.join(
        fixture.directory,
        "scripts/lib/generation/runtime/source-runtime.ts"
      )
    );
    const renamed = await prepareFixtureActivation(fixture);
    assert.ok(renamed.activeCheckIds.includes("script:test:generated-file"));
    await publishFixtureReceipts(fixture, renamed);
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
  });
});
