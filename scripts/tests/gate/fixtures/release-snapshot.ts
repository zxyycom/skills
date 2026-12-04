import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { unzipSync } from "fflate";
import {
  createGitRepositoryFixture,
  runGit
} from "../../../../tools/shared/tests/git-fixture.ts";
import { prepareSkillPackageRelease } from "../../../lib/skill-package/skill-package-release.ts";
import {
  createReleaseTestDefinition,
  runDefinition,
  skillMarkdown,
  withTemporaryDirectory
} from "../vibe-check-test-support.ts";

await withTemporaryDirectory(
  "skills-vibe-release-snapshot-",
  async (directory) => {
    const { repositoryRoot } = await createGitRepositoryFixture({
      fixtureRoot: fileURLToPath(
        new URL("./release-repository/", import.meta.url)
      ),
      parentDirectory: directory,
      repositoryName: "repository",
      userEmail: "skills@example.test",
      userName: "Skills Test"
    });
    const entry = "skills/alpha/SKILL.md";
    const entryPath = path.join(repositoryRoot, entry);
    const captured = skillMarkdown(2, "captured content");
    const later = skillMarkdown(1, "later index content");
    await fs.writeFile(entryPath, captured);
    runGit(repositoryRoot, ["add", entry]);

    const result = await runDefinition(
      createReleaseTestDefinition({
        prepareRelease: async (workspaceRoot, baselineRef) => {
          const prepared = await prepareSkillPackageRelease(
            workspaceRoot,
            baselineRef
          );
          // The later content changes without a version bump against the baseline.
          await fs.writeFile(entryPath, later);
          runGit(workspaceRoot, ["add", entry]);
          return prepared;
        }
      }),
      repositoryRoot,
      ["release"]
    );
    assert.equal(result.aggregate, "passed");
    assert.equal(runGit(repositoryRoot, ["show", `:${entry}`]), later);
    const stagesRoot = path.join(repositoryRoot, "dist", "skill-release");
    const stages = await fs.readdir(stagesRoot);
    assert.equal(stages.length, 1);
    const [stage] = stages;
    assert.ok(stage?.startsWith("package-"));
    const zip = unzipSync(
      await fs.readFile(path.join(stagesRoot, stage, "packages", "alpha.zip"))
    );
    assert.equal(
      Buffer.from(zip["alpha/SKILL.md"] ?? []).toString("utf8"),
      captured
    );
    assert.doesNotMatch(
      JSON.stringify(result.snapshot),
      /"(?:handoff|snapshot)"\s*:/u
    );
  }
);
