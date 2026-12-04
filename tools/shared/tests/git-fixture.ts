import { execFileSync } from "node:child_process";
import fs from "node:fs/promises";
import path from "node:path";

const currentWorkspacePath = Buffer.from(process.cwd());

// A private worktree must not inherit the caller's index, config, or hook paths.
export function isolatedGitFixtureEnvironment(): NodeJS.ProcessEnv {
  return {
    ...Object.fromEntries(
      Object.entries(process.env).filter(([key]) => !/^GIT_/iu.test(key))
    ),
    // Git for Windows accepts /dev/null, not Node's native Windows device path.
    GIT_CONFIG_GLOBAL: "/dev/null",
    GIT_CONFIG_NOSYSTEM: "1",
    GIT_ATTR_NOSYSTEM: "1"
  };
}

export function initializeGitFixture(repositoryRoot: string): void {
  const environment = isolatedGitFixtureEnvironment();
  runGit(
    repositoryRoot,
    ["init", "--quiet", "--template=", "--initial-branch=main"],
    environment
  );
  // A product subprocess may reopen the fixture without this environment.
  runGit(
    repositoryRoot,
    ["config", "--local", "core.excludesFile", "/dev/null"],
    environment
  );
}

export type GitRepositoryFixture = Readonly<{
  baselineRevision: string;
  repositoryRoot: string;
}>;

export type GitRepositoryFixtureOptions = Readonly<{
  fixtureRoot: string;
  parentDirectory: string;
  prepareRepository?: (repositoryRoot: string) => Promise<void>;
  repositoryName: string;
  userEmail: string;
  userName: string;
}>;

/**
 * Materializes a checked-in ordinary file tree as a private Git repository.
 * Fixture sources intentionally cannot contain Git metadata or links because
 * every consumer needs a new repository with independently mutable state.
 */
export async function createGitRepositoryFixture(
  options: GitRepositoryFixtureOptions
): Promise<GitRepositoryFixture> {
  await assertOrdinaryFixtureTree(options.fixtureRoot);
  const repositoryRoot = path.join(
    options.parentDirectory,
    options.repositoryName
  );
  await fs.cp(options.fixtureRoot, repositoryRoot, { recursive: true });
  await options.prepareRepository?.(repositoryRoot);
  initializeGitFixture(repositoryRoot);
  const environment = {
    ...isolatedGitFixtureEnvironment(),
    GIT_AUTHOR_DATE: "946684800 +0000",
    GIT_COMMITTER_DATE: "946684800 +0000"
  };
  const git = (args: readonly string[]) =>
    runGit(repositoryRoot, args, environment);
  git(["config", "core.autocrlf", "false"]);
  git(["config", "user.email", options.userEmail]);
  git(["config", "user.name", options.userName]);
  git(["add", "."]);
  git(["commit", "--quiet", "--message", "fixture"]);

  return {
    baselineRevision: git(["rev-parse", "HEAD"]).trim(),
    repositoryRoot
  };
}

async function assertOrdinaryFixtureTree(root: string): Promise<void> {
  const entries = await fs.readdir(root, { withFileTypes: true });
  for (const entry of entries) {
    const entryPath = path.join(root, entry.name);
    if (entry.name === ".git") {
      throw new Error(`Git fixture must not contain .git: ${entryPath}`);
    }
    if (entry.isSymbolicLink()) {
      throw new Error(
        `Git fixture must not contain symbolic links: ${entryPath}`
      );
    }
    if (entry.isDirectory()) {
      await assertOrdinaryFixtureTree(entryPath);
      continue;
    }
    if (entry.isFile()) {
      const contents = await fs.readFile(entryPath);
      if (contents.includes(currentWorkspacePath)) {
        throw new Error(
          `Git fixture must not depend on the current workspace path: ${entryPath}`
        );
      }
    }
  }
}

export function runGit(
  workingDirectory: string,
  args: readonly string[],
  environment: NodeJS.ProcessEnv = isolatedGitFixtureEnvironment()
): string {
  return execFileSync("git", ["-C", workingDirectory, ...args], {
    encoding: "utf8",
    env: environment,
    windowsHide: true
  });
}
