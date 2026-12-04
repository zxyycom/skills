import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import {
  initializeGitFixture,
  isolatedGitFixtureEnvironment,
  runGit
} from "../../../../../tools/shared/tests/git-fixture.ts";
import { withTemporaryDirectory } from "../../../../tests/gate/vibe-check-test-support.ts";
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

type GitImpactTestFixture = ImpactTestFixture &
  Readonly<{ git: (args: readonly string[]) => string }>;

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
  operation: (fixture: GitImpactTestFixture) => Promise<void>
): Promise<void> {
  await withTemporaryDirectory("skills-gate-impact-", async (directory) => {
    const environment = isolatedGitFixtureEnvironment();
    const git = (args: readonly string[]) =>
      runGit(directory, args, environment);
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
    initializeGitFixture(directory);
    await operation({
      cacheDirectory: path.join(directory, ".log", "gate-cache"),
      captureDependencies: {
        async captureCommand(command, args) {
          // Only path membership needs real Git; malformed bytes are tested separately.
          return Buffer.from(
            command === "git" && args[0] === "ls-files"
              ? git(args)
              : JSON.stringify([command, args])
          );
        },
        environment: {}
      },
      directory,
      git,
      passedCheckIds: new Set(baseGateCheckIds)
    });
  });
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
  assert.equal(
    first.kind,
    "incremental",
    first.kind === "fallback"
      ? first.fallbackDetail
      : "expected a receipt-capable plan"
  );
  assert.equal(first.activeCheckIds.length, baseGateCheckIds.length);
  assert.ok(first.decisions.every(({ action }) => action === "execute"));
  assert.deepEqual(await publishFixtureReceipts(fixture, first), {
    published: true,
    receiptCount: baseGateCheckIds.length
  });
}
