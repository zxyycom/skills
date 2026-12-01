import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { after, type TestContext } from "node:test";
import { promisify } from "node:util";
import { syncTestEvidenceIndex } from "../src/core.ts";
import { writeCaseFixture } from "./core-test-support.ts";

export const integrationBudget = {
  // A private repo plus a real multi-process Git transaction.
  git: { timeout: 30_000 },
  // 1001 real files and a full authoritative filesystem search.
  largeCatalog: { timeout: 60_000 }
};

const exec = promisify(execFile);
type FixtureAction = (root: string) => Promise<void>;
type GitBaseline = "indexed" | "source-only";
const gitTemplates = new Map<GitBaseline, Promise<string>>();

const repositoryOverrides = new Set([
  "GIT_ALTERNATE_OBJECT_DIRECTORIES",
  "GIT_COMMON_DIR",
  "GIT_CONFIG",
  "GIT_CONFIG_GLOBAL",
  "GIT_CONFIG_PARAMETERS",
  "GIT_CONFIG_SYSTEM",
  "GIT_DIR",
  "GIT_GRAFT_FILE",
  "GIT_IMPLICIT_WORK_TREE",
  "GIT_INDEX_FILE",
  "GIT_NAMESPACE",
  "GIT_OBJECT_DIRECTORY",
  "GIT_QUARANTINE_PATH",
  "GIT_SHALLOW_FILE",
  "GIT_WORK_TREE"
]);

export function assertFixtureGitEnvironment(): void {
  for (const name of Object.keys(process.env)) {
    // The production API discovers and opens Git itself. Reject ambient
    // redirection rather than changing the pending-index behavior under test.
    const override =
      repositoryOverrides.has(name.toUpperCase()) ||
      (/^GIT_CONFIG_KEY_\d+$/iu.test(name) &&
        !/^(credential|http)\./iu.test(process.env[name] ?? ""));
    assert.ok(!override, `Unsafe inherited Git fixture override: ${name}`);
  }
}

export function fixtureGit(root: string, args: readonly string[]) {
  assertFixtureGitEnvironment();
  const gitDirectory = path.join(root, ".git");
  return exec(
    "git",
    ["-C", root, "--git-dir", gitDirectory, "--work-tree", root, ...args],
    {
      env: { ...process.env, GIT_INDEX_FILE: path.join(gitDirectory, "index") },
      windowsHide: true
    }
  );
}

export function withDiskFixture(action: FixtureAction) {
  return async (context: TestContext): Promise<void> => {
    const work = runDiskFixture(action);
    // Bun may time out without aborting the callback. Drain before the next
    // test starts; the main await below still reports ordinary test failures.
    context.after(async () => {
      await Promise.allSettled([work]);
    });
    await work;
  };
}

async function runDiskFixture(action: FixtureAction): Promise<void> {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), "test-evidence-disk-"));
  try {
    await action(root);
  } finally {
    await removeFixture(root);
  }
}

export function withGitFixture(
  action: FixtureAction,
  baseline: GitBaseline = "indexed"
) {
  return withDiskFixture(async (root) => {
    assertFixtureGitEnvironment();
    const template = await gitTemplate(baseline);
    // Copy the object database, index and working files, never share mutable
    // Git state or alternates with another test or the enclosing checkout.
    await fs.cp(template, root, { recursive: true });
    await action(root);
  });
}

function gitTemplate(baseline: GitBaseline): Promise<string> {
  const existing = gitTemplates.get(baseline);
  if (existing !== undefined) return existing;
  const created = buildGitTemplate(baseline).catch((error: unknown) => {
    gitTemplates.delete(baseline);
    throw error;
  });
  gitTemplates.set(baseline, created);
  return created;
}

async function buildGitTemplate(baseline: GitBaseline): Promise<string> {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), "test-evidence-git-"));
  try {
    await writeCaseFixture(root);
    await fixtureGit(root, ["init", "--template="]);
    // Override init's absolute worktree so the config survives template copy.
    await fs.appendFile(
      path.join(root, ".git", "config"),
      "\n[core]\n\tworktree = ..\n\thooksPath = .git/hooks\n\tfsmonitor = false\n"
    );
    if (baseline === "indexed") {
      const result = await syncTestEvidenceIndex({
        workspaceRoot: root,
        mode: "write"
      });
      assert.equal(result.status, "ok", JSON.stringify(result.diagnostics));
    }
    await fixtureGit(root, ["-c", "core.autocrlf=false", "add", "."]);
    await fixtureGit(root, [
      "-c",
      "user.email=test@example.invalid",
      "-c",
      "user.name=Test",
      "commit",
      "--no-gpg-sign",
      "-m",
      "baseline"
    ]);
    return root;
  } catch (error) {
    await removeFixture(root);
    throw error;
  }
}

function removeFixture(root: string): Promise<void> {
  return fs.rm(root, { recursive: true, force: true });
}

after(async () => {
  await Promise.all(
    [...gitTemplates.values()].map(async (template) =>
      removeFixture(await template)
    )
  );
});
