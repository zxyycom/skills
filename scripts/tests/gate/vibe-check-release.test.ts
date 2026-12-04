import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { isolatedGitFixtureEnvironment } from "../../../tools/shared/tests/git-fixture.ts";
import { releaseSnapshotCheckId } from "../../lib/vibe-gate.ts";
import {
  createReleasePackageStage,
  packIsolatedSkillSnapshot
} from "../../lib/record-native/staging.ts";
import type { PreparedSkillPackageRelease } from "../../lib/skill-package/skill-package-release.ts";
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

test("release authorization and package use the snapshot captured before the index changes", () => {
  const env = isolatedGitFixtureEnvironment();
  delete env.SKILL_RELEASE_STAGE;
  // Production Git reads inherit the process environment too.
  execFileSync(
    process.execPath,
    [fileURLToPath(new URL("./fixtures/release-snapshot.ts", import.meta.url))],
    { env, stdio: "pipe", timeout: 30_000, windowsHide: true }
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
