import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { unzipSync } from "fflate";
import {
  createGitRepositoryFixture,
  runGit
} from "../../../tools/shared/tests/git-fixture.ts";
import { releaseSnapshotCheckId } from "../../lib/vibe-gate.ts";
import {
  createReleasePackageStage,
  packIsolatedSkillSnapshot
} from "../../lib/record-native/staging.ts";
import {
  prepareSkillPackageRelease,
  type PreparedSkillPackageRelease
} from "../../lib/skill-package/skill-package-release.ts";
import {
  createReleaseTestDefinition,
  outcomeFor,
  runDefinition,
  skillMarkdown,
  withTemporaryDirectory
} from "./vibe-check-test-support.ts";

const emptyRelease: PreparedSkillPackageRelease = {
  baseline: { revision: "fixture", skills: {} },
  baselineRef: "HEAD",
  currentPackage: { aggregateHash: "fixture", versions: {} },
  snapshot: { filesBySkill: new Map(), skills: [] },
  versionIssues: []
};

test("release authorization and package use the snapshot captured before the index changes", async () => {
  await withTemporaryDirectory(
    "skills-vibe-release-snapshot-",
    async (directory) => {
      const { repositoryRoot } = await createGitRepositoryFixture({
        fixtureRoot: fileURLToPath(
          new URL("./fixtures/release-repository/", import.meta.url)
        ),
        parentDirectory: directory,
        repositoryName: "repository",
        userEmail: "skills@example.test",
        userName: "Skills Test"
      });
      const entry = "skills/alpha/SKILL.md";
      const entryPath = path.join(repositoryRoot, entry);
      const captured = skillMarkdown(2, "captured content");
      await fs.writeFile(entryPath, captured);
      runGit(repositoryRoot, ["add", entry]);

      const result = await runDefinition(
        createReleaseTestDefinition({
          prepareRelease: async (workspaceRoot, baselineRef) => {
            const prepared = await prepareSkillPackageRelease(
              workspaceRoot,
              baselineRef
            );
            // This update would fail version authorization if it replaced the capture.
            await fs.writeFile(
              entryPath,
              skillMarkdown(1, "later index content")
            );
            runGit(workspaceRoot, ["add", entry]);
            return prepared;
          }
        }),
        repositoryRoot,
        ["release"]
      );
      assert.equal(result.aggregate, "passed");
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
});

test("release preparation or version failure blocks packaging", async () => {
  await withTemporaryDirectory(
    "skills-vibe-release-blocks-",
    async (directory) => {
      let unavailable = false;
      let packed = false;
      const definition = createReleaseTestDefinition({
        prepareRelease: async () => {
          if (unavailable) throw new Error("Git resolver unavailable");
          return {
            ...emptyRelease,
            versionIssues: ["alpha version did not increase"]
          };
        },
        packRelease: async () => {
          packed = true;
        }
      });
      const invalidVersion = await runDefinition(definition, directory, [
        "release"
      ]);
      assert.equal(invalidVersion.aggregate, "failed");
      assert.equal(
        outcomeFor(invalidVersion, "release:skill-version").status,
        "failed"
      );
      assert.ok(
        invalidVersion.checkMessages.some(
          ({ checkId, message }) =>
            checkId === "release:skill-version" &&
            message.includes("alpha version did not increase")
        )
      );
      assert.equal(packed, false);

      unavailable = true;
      const failedPreparation = await runDefinition(definition, directory, [
        "release"
      ]);
      assert.equal(failedPreparation.aggregate, "failed");
      assert.equal(
        outcomeFor(failedPreparation, releaseSnapshotCheckId).status,
        "unavailable"
      );
      assert.equal(packed, false);
    }
  );
});

test("release packaging errors fail delivery", async () => {
  await withTemporaryDirectory(
    "gate-release-final-failure-",
    async (directory) => {
      const failed = await runDefinition(
        createReleaseTestDefinition({
          prepareRelease: async () => emptyRelease,
          packRelease: async () => {
            throw new Error("fixture pack failed");
          }
        }),
        directory,
        ["release"]
      );
      assert.equal(failed.aggregate, "failed");
      assert.equal(outcomeFor(failed, "pack:skills").status, "failed");
      assert.ok(
        failed.checkMessages.some(
          ({ checkId, message }) =>
            checkId === "pack:skills" && message.includes("fixture pack failed")
        )
      );
    }
  );
});

test("release packaging isolates an exclusive stage and preserves existing dist outputs", async () => {
  await withTemporaryDirectory(
    "skills-vibe-isolated-release-",
    async (directory) => {
      const dist = path.join(directory, "dist");
      await assert.rejects(
        createReleasePackageStage(directory, "../unsafe"),
        /safe leaf/u
      );
      await assert.rejects(fs.access(dist), { code: "ENOENT" });
      const releaseRoot = path.join(dist, "skill-release");
      await fs.mkdir(releaseRoot, { recursive: true });
      await fs.writeFile(path.join(dist, "sentinel"), "preserve");
      await fs.writeFile(path.join(releaseRoot, "previous"), "preserve stage");

      const name = "package-fixture";
      const packages = path.join(releaseRoot, name, "packages");
      const snapshot = {
        skills: [
          { directory: path.join(directory, "skills", "alpha"), name: "alpha" }
        ],
        filesBySkill: new Map([
          [
            "alpha",
            [
              {
                path: "SKILL.md",
                data: Buffer.from(skillMarkdown(2, "fixture"))
              }
            ]
          ]
        ])
      };
      await packIsolatedSkillSnapshot(snapshot, directory, name);
      const archive = path.join(packages, "alpha.zip");
      const archiveBytes = await fs.readFile(archive);
      assert.ok(archiveBytes.length > 0);
      const existingFile = path.join(packages, "sentinel");
      await fs.writeFile(existingFile, "preserve existing package stage");
      await assert.rejects(
        packIsolatedSkillSnapshot(snapshot, directory, name),
        { code: "EEXIST" }
      );
      assert.deepEqual(await fs.readFile(archive), archiveBytes);
      assert.equal(
        await fs.readFile(existingFile, "utf8"),
        "preserve existing package stage"
      );
      assert.equal(
        await fs.readFile(path.join(dist, "sentinel"), "utf8"),
        "preserve"
      );
      assert.equal(
        await fs.readFile(path.join(releaseRoot, "previous"), "utf8"),
        "preserve stage"
      );
    }
  );
});
