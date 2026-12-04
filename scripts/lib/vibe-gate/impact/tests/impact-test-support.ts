import assert from "node:assert/strict";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import {
  runGit,
  withTemporaryDirectory
} from "../../../../tests/gate/vibe-check-test-support.ts";
import { captureCommand as captureGateCommand } from "../impact-toolchain.ts";
import {
  baseGateCheckIds,
  prepareGateActivation,
  publishGateReceipts,
  type GateActivationPlan
} from "../impact.ts";

export type ImpactTestCaptureDependencies = Readonly<{
  captureCommand: (
    command: string,
    arguments_: readonly string[],
    cwd: string
  ) => Promise<Buffer>;
  environment?: Readonly<Record<string, string | undefined>>;
}>;

export type ImpactTestFixture = Readonly<{
  cacheDirectory: string;
  captureDependencies: ImpactTestCaptureDependencies;
  directory: string;
  passedCheckIds: ReadonlySet<string>;
}>;

function isFixedGitIdentityProbe(args: readonly string[]): boolean {
  return (
    (args.length === 1 && args[0] === "--version") ||
    (args.length === 3 &&
      args[0] === "config" &&
      args[1] === "--null" &&
      args[2] === "--list")
  );
}

export async function writeImpactFixture(
  directory: string,
  relativePath: string,
  contents: string
): Promise<void> {
  const target = path.join(directory, ...relativePath.split("/"));
  await fs.mkdir(path.dirname(target), { recursive: true });
  await fs.writeFile(target, contents);
}

/** Real files and receipt storage, with no Git state or executable probes. */
export async function withDiskImpactFixture(
  operation: (fixture: ImpactTestFixture) => Promise<void>
): Promise<void> {
  await withTemporaryDirectory(
    "skills-gate-impact-disk-",
    async (directory) => {
      await operation({
        cacheDirectory: path.join(directory, ".log", "gate-cache"),
        captureDependencies: {
          captureCommand: (command, args) =>
            Promise.resolve(
              command === "git" && args[0] === "ls-files"
                ? Buffer.alloc(0)
                : Buffer.from(JSON.stringify([command, args]))
            ),
          environment: {}
        },
        directory,
        passedCheckIds: new Set(baseGateCheckIds)
      });
    }
  );
}

export async function withImpactFixture(
  operation: (fixture: ImpactTestFixture) => Promise<void>
): Promise<void> {
  const directory = await fs.mkdtemp(
    path.join(os.tmpdir(), "skills-gate-impact-")
  );
  const gitCaptures: Promise<Buffer>[] = [];
  // Version and bootstrap config are fixed for this private Git fixture.
  // Index, worktree and membership queries must read Git on every snapshot.
  const gitIdentity = new Map<string, Buffer>();
  try {
    await writeImpactFixture(directory, ".gitignore", ".log/\n");
    await writeImpactFixture(directory, "package.json", '{"private":true}\n');
    await writeImpactFixture(directory, "docs/README.md", "# Fixture\n");
    await writeImpactFixture(
      directory,
      "tools/change-plan/src/value.ts",
      "export const value = 1;\n"
    );
    await writeImpactFixture(
      directory,
      "tools/shared/src/value.ts",
      "export const shared = 1;\n"
    );
    runGit(directory, ["init", "--quiet", "--template="]);
    await operation({
      cacheDirectory: path.join(directory, ".log", "gate-cache"),
      captureDependencies: {
        async captureCommand(command, arguments_, cwd) {
          if (command !== "git")
            return Buffer.from(JSON.stringify([command, arguments_]));
          const identityKey = isFixedGitIdentityProbe(arguments_)
            ? JSON.stringify([cwd, arguments_])
            : undefined;
          const saved =
            identityKey === undefined
              ? undefined
              : gitIdentity.get(identityKey);
          if (saved !== undefined) return saved;
          const capture = captureGateCommand(command, arguments_, cwd);
          gitCaptures.push(capture);
          const result = await capture;
          if (identityKey !== undefined) gitIdentity.set(identityKey, result);
          return result;
        }
      },
      directory,
      passedCheckIds: new Set(baseGateCheckIds)
    });
  } finally {
    // A failed snapshot can settle before other probes release this directory.
    await Promise.allSettled(gitCaptures);
    await fs.rm(directory, { force: true, recursive: true });
  }
}

export async function prepareFixtureActivation(
  fixture: ImpactTestFixture,
  captureDependencies: ImpactTestCaptureDependencies = fixture.captureDependencies
): Promise<GateActivationPlan> {
  return await prepareGateActivation({
    cacheDirectory: fixture.cacheDirectory,
    captureDependencies,
    release: false,
    workspaceRoot: fixture.directory
  });
}

export async function publishFixtureReceipts(
  fixture: ImpactTestFixture,
  plan: GateActivationPlan,
  passedCheckIds: ReadonlySet<string> = fixture.passedCheckIds,
  captureDependencies: ImpactTestCaptureDependencies = fixture.captureDependencies
) {
  return await publishGateReceipts(
    plan,
    { runSucceeded: true, passedCheckIds },
    fixture.directory,
    captureDependencies
  );
}

export async function publishInitialFixtureReceipts(
  fixture: ImpactTestFixture
): Promise<void> {
  const first = await prepareFixtureActivation(fixture);
  assert.equal(first.kind, "incremental");
  assert.equal(first.activeCheckIds.length, baseGateCheckIds.length);
  assert.ok(first.decisions.every(({ action }) => action === "execute"));
  assert.deepEqual(await publishFixtureReceipts(fixture, first), {
    published: true,
    receiptCount: baseGateCheckIds.length
  });
}
