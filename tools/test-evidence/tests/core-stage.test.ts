import assert from "node:assert/strict";
import test from "node:test";
import { stageTestEvidenceIndex, syncTestEvidenceIndex } from "../src/core.ts";
import { fixture, fs, parseIndexJson, path } from "./core-test-support.ts";
import {
  assertFixtureGitEnvironment,
  fixtureGit,
  integrationBudget,
  withGitFixture
} from "./core-integration-test-support.ts";

test("stage validates selection before consulting Git or creating an index", async (context) => {
  assertFixtureGitEnvironment();
  const root = await fixture(context);
  const invalid = await stageTestEvidenceIndex({
    workspaceRoot: root,
    caseIds: ["not-a-case-id"]
  });
  assert.equal(invalid.state, "selection-invalid");
  await assert.rejects(fs.lstat(path.join(root, ".git")));
  const unavailable = await stageTestEvidenceIndex({
    workspaceRoot: root,
    caseIds: ["AUTH-ROLE-ACCESS-001"]
  });
  assert.equal(unavailable.state, "revision-read-failed");
  await assert.rejects(
    fs.lstat(path.join(root, "docs/test-evidence/test-evidence-index.json"))
  );
});

test(
  "stage preserves an existing conflicting pending index",
  integrationBudget.git,
  withGitFixture(async (stagedRoot) => {
    await fs.appendFile(
      path.join(stagedRoot, "docs/test-evidence/cases/access.md"),
      "\n"
    );
    await syncTestEvidenceIndex({ workspaceRoot: stagedRoot, mode: "write" });
    const indexPath = "docs/test-evidence/test-evidence-index.json";
    await fixtureGit(stagedRoot, ["add", indexPath]);
    const pending = await fixtureGit(stagedRoot, ["show", `:${indexPath}`]);
    const conflict = await stageTestEvidenceIndex({
      workspaceRoot: stagedRoot,
      caseIds: ["AUTH-ROLE-ACCESS-001"]
    });
    assert.equal(conflict.state, "pending-conflict");
    assert.equal(
      (await fixtureGit(stagedRoot, ["show", `:${indexPath}`])).stdout,
      pending.stdout
    );
  })
);

test(
  "stage overlays only selected Case revisions onto the Git baseline",
  integrationBudget.git,
  withGitFixture(async (root) => {
    const indexPath = "docs/test-evidence/test-evidence-index.json";
    const baseline = parseIndexJson(
      (await fixtureGit(root, ["show", `HEAD:${indexPath}`])).stdout
    );
    await fs.appendFile(
      path.join(root, "docs/test-evidence/cases/access.md"),
      "\n"
    );
    await fs.appendFile(
      path.join(root, "docs/test-evidence/cases/second.md"),
      "\n"
    );
    await syncTestEvidenceIndex({ workspaceRoot: root, mode: "write" });
    const staged = await stageTestEvidenceIndex({
      workspaceRoot: root,
      caseIds: ["AUTH-ROLE-ACCESS-001"]
    });
    assert.equal(staged.status, "ok");
    const overlay = parseIndexJson(
      (await fixtureGit(root, ["show", `:${indexPath}`])).stdout
    );
    assert.notEqual(
      overlay.sourceRevision.entries["AUTH-ROLE-ACCESS-001"],
      baseline.sourceRevision.entries["AUTH-ROLE-ACCESS-001"]
    );
    assert.equal(
      overlay.sourceRevision.entries["AUTH-ROLE-ACCESS-002"],
      baseline.sourceRevision.entries["AUTH-ROLE-ACCESS-002"]
    );
  })
);

test(
  "stage bootstraps a missing HEAD index with only selected Cases",
  integrationBudget.git,
  withGitFixture(async (bootstrap) => {
    await syncTestEvidenceIndex({ workspaceRoot: bootstrap, mode: "write" });
    const bootstrapped = await stageTestEvidenceIndex({
      workspaceRoot: bootstrap,
      caseIds: ["AUTH-ROLE-ACCESS-001"]
    });
    assert.equal(bootstrapped.status, "ok", JSON.stringify(bootstrapped));
    assert.deepEqual(
      Object.keys(
        parseIndexJson(
          (
            await fixtureGit(bootstrap, [
              "show",
              ":docs/test-evidence/test-evidence-index.json"
            ])
          ).stdout
        ).entries
      ),
      ["AUTH-ROLE-ACCESS-001"]
    );
  }, "source-only")
);

test(
  "stage reports unchanged selection without modifying the Git index",
  integrationBudget.git,
  withGitFixture(async (root) => {
    const unchanged = await stageTestEvidenceIndex({
      workspaceRoot: root,
      caseIds: ["AUTH-ROLE-ACCESS-001"]
    });
    assert.equal(unchanged.status, "ok");
    assert.equal(unchanged.state, "unchanged");
    assert.equal(
      (await fixtureGit(root, ["diff", "--cached", "--name-only"])).stdout,
      ""
    );
  })
);

test(
  "stage rejects missing selected Case IDs without changing working or pending bytes",
  integrationBudget.git,
  withGitFixture(async (root) => {
    const indexPath = "docs/test-evidence/test-evidence-index.json";
    const cachedBefore = await fixtureGit(root, ["show", `:${indexPath}`]);
    const workingBefore = await fs.readFile(path.join(root, indexPath), "utf8");
    const missing = await stageTestEvidenceIndex({
      workspaceRoot: root,
      caseIds: ["AUTH-ROLE-ACCESS-999"]
    });
    assert.equal(missing.state, "selection-invalid");
    assert.ok(
      missing.diagnostics.some(
        (entry) => entry.code === "state-index.selected-id-missing"
      )
    );
    assert.equal(
      await fs.readFile(path.join(root, indexPath), "utf8"),
      workingBefore
    );
    assert.equal(
      (await fixtureGit(root, ["show", `:${indexPath}`])).stdout,
      cachedBefore.stdout
    );
  })
);

test(
  "stage removes all selected Cases from the Git index when the catalog becomes empty",
  integrationBudget.git,
  withGitFixture(async (root) => {
    await fs.rm(path.join(root, "docs/test-evidence/cases/access.md"));
    await fs.rm(path.join(root, "docs/test-evidence/cases/second.md"));
    await syncTestEvidenceIndex({ workspaceRoot: root, mode: "write" });
    const emptied = await stageTestEvidenceIndex({
      workspaceRoot: root,
      caseIds: ["AUTH-ROLE-ACCESS-001", "AUTH-ROLE-ACCESS-002"]
    });
    assert.equal(emptied.status, "ok");
    const emptyIndex = parseIndexJson(
      (
        await fixtureGit(root, [
          "show",
          ":docs/test-evidence/test-evidence-index.json"
        ])
      ).stdout
    );
    assert.deepEqual(emptyIndex.entries, {});
  })
);
