import { createHash } from "node:crypto";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import type {
  RepositoryTestSource,
  RepositoryTestSnapshot,
  SnapshotOptions,
  TestCommand
} from "./snapshot-types.ts";
import {
  repositoryTestProjectId,
  repositoryTestScopeId
} from "./snapshot-types.ts";
import {
  commandKey,
  legacyBunSelectors,
  parseRepositoryTestCommands,
  selector
} from "./snapshot-commands.ts";
import { snapshotFailure } from "./snapshot-files.ts";
import { collectCargoEntities } from "./snapshot-cargo.ts";
import { SnapshotModuleScan } from "./snapshot-ast-scan.ts";
import { collectRegistration } from "./snapshot-junit.ts";
import {
  assertSupportedRegistrationShape,
  registrationClosures,
  registrationDefinitions,
  type RegistrationDefinitionsByCommand
} from "./snapshot-registrations.ts";
import {
  excludedSnapshotOutput,
  sourceFingerprint
} from "./snapshot-source.ts";

export type {
  RepositoryTestEntity,
  RepositoryTestSnapshot,
  RepositoryTestSource
} from "./snapshot-types.ts";
export { parseRepositoryTestCommands } from "./snapshot-commands.ts";
export { parseSkippedJUnit } from "./snapshot-junit.ts";
export { repositoryTestEvidenceSource } from "./snapshot-source.ts";

const registrationBatchSize = 2;

function validateExpectedSource(
  expectedSource: RepositoryTestSource | undefined
): void {
  if (expectedSource === undefined) return;
  if (
    expectedSource.projectId !== repositoryTestProjectId ||
    expectedSource.scopeId !== repositoryTestScopeId ||
    !/^[a-f0-9]{64}$/u.test(expectedSource.revision)
  ) {
    throw snapshotFailure(
      "expected source does not match the repository source scope"
    );
  }
}

function entityId(file: string, name: string): string {
  return `test:${createHash("sha256")
    .update(JSON.stringify([file, name]))
    .digest("hex")}`;
}

function addRegisteredTests(
  entities: Map<string, { locators: Set<string>; name: string }>,
  command: TestCommand,
  tests: Awaited<ReturnType<typeof collectRegistration>>
): void {
  for (const test of tests) {
    const id = entityId(test.file, test.name);
    const directLocator = `${test.file} > ${test.name}`;
    const locators = [
      directLocator,
      `${selector(command)} :: ${directLocator}`,
      ...legacyBunSelectors(command, test.name)
    ];
    const existing = entities.get(id);
    if (existing === undefined) {
      entities.set(id, { locators: new Set(locators), name: test.name });
    } else if (existing.name !== test.name) {
      throw snapshotFailure(`conflicting names for registered testcase ${id}`);
    } else {
      for (const locator of locators) existing.locators.add(locator);
    }
  }
}

async function collectRepositoryEntities(
  workspaceRoot: string,
  commands: readonly TestCommand[],
  definitionsByCommand: RegistrationDefinitionsByCommand,
  reportDirectory: string
): Promise<RepositoryTestSnapshot["entities"]> {
  const entities = new Map<string, { locators: Set<string>; name: string }>();
  for (let index = 0; index < commands.length; index += registrationBatchSize) {
    const batch = commands.slice(index, index + registrationBatchSize);
    // Keep each command isolated. Wait for its batch before removing reports,
    // and report failures in command order.
    const registrations = await Promise.allSettled(
      batch.map(async (command, offset) => {
        const definitions = definitionsByCommand.get(commandKey(command));
        if (definitions === undefined) {
          throw snapshotFailure(
            `missing static registration definitions for ${command.scriptName} (${selector(command)})`
          );
        }
        const tests = await collectRegistration(
          workspaceRoot,
          command,
          path.join(reportDirectory, `${index + offset}.xml`),
          definitions
        );
        return { command, tests };
      })
    );
    for (const registration of registrations) {
      if (registration.status === "rejected") throw registration.reason;
      const { command, tests } = registration.value;
      addRegisteredTests(entities, command, tests);
    }
  }
  return Array.from(entities, ([id, entity]) => ({
    id,
    locators: [...entity.locators].sort(),
    name: entity.name
  }));
}

function assertUnchangedSource(
  before: RepositoryTestSource,
  after: RepositoryTestSource
): void {
  if (
    before.projectId !== after.projectId ||
    before.revision !== after.revision ||
    before.scopeId !== after.scopeId
  ) {
    throw snapshotFailure(
      "source inputs changed while collecting the repository test snapshot"
    );
  }
}

// The caller supplies a pre-enumeration fingerprint and independently
// checks it after collection, before publishing the snapshot or its cache.
export async function collectRepositoryTestInventory(
  workspaceRoot: string,
  source: RepositoryTestSource
): Promise<RepositoryTestSnapshot> {
  const commands = await parseRepositoryTestCommands(workspaceRoot);
  const modules = new SnapshotModuleScan(workspaceRoot);
  const closures = await registrationClosures(workspaceRoot, commands, modules);
  const matches = await assertSupportedRegistrationShape(
    workspaceRoot,
    closures,
    modules
  );
  const definitions = registrationDefinitions(workspaceRoot, closures, matches);
  const reportDirectory = await fs.mkdtemp(
    path.join(os.tmpdir(), "skills-test-evidence-")
  );
  try {
    const entities = [
      ...(await collectRepositoryEntities(
        workspaceRoot,
        commands,
        definitions,
        reportDirectory
      ))
    ];
    entities.push(...(await collectCargoEntities(workspaceRoot)));
    entities.sort((left, right) => left.id.localeCompare(right.id));
    return {
      completeness: "complete",
      entities,
      schemaVersion: 2,
      source
    };
  } finally {
    await fs.rm(reportDirectory, { force: true, recursive: true });
  }
}

export async function createRepositoryTestEvidenceSnapshot(
  options: SnapshotOptions
): Promise<RepositoryTestSnapshot> {
  const root = path.resolve(options.workspaceRoot);
  validateExpectedSource(options.expectedSource);
  const excluded = excludedSnapshotOutput(root, options.outputPath);
  const before =
    options.expectedSource ?? (await sourceFingerprint(root, excluded));
  const snapshot = await collectRepositoryTestInventory(root, before);
  assertUnchangedSource(before, await sourceFingerprint(root, excluded));
  return snapshot;
}

export async function writeRepositoryTestEvidenceSnapshot(
  workspaceRoot: string,
  outputPath: string,
  options: Readonly<{ expectedSource?: RepositoryTestSource }> = {}
): Promise<RepositoryTestSnapshot> {
  const root = path.resolve(workspaceRoot);
  const resolvedOutput = path.resolve(root, outputPath);
  try {
    await fs.lstat(resolvedOutput);
    throw snapshotFailure(
      `exclusive snapshot output already exists: ${outputPath}`
    );
  } catch (error) {
    if (
      !(error instanceof Error) ||
      !("code" in error) ||
      error.code !== "ENOENT"
    ) {
      throw error;
    }
  }
  const snapshot = await createRepositoryTestEvidenceSnapshot({
    ...options,
    outputPath: resolvedOutput,
    workspaceRoot: root
  });
  try {
    await fs.writeFile(
      resolvedOutput,
      `${JSON.stringify(snapshot, null, 2)}\n`,
      { encoding: "utf8", flag: "wx" }
    );
  } catch (error) {
    throw snapshotFailure(
      `could not publish exclusive snapshot output ${outputPath}: ${error instanceof Error ? error.message : String(error)}`
    );
  }
  return snapshot;
}

function parseSnapshotArguments(argv: readonly string[]): string {
  if (argv.length !== 2 || argv[0] !== "--output" || argv[1] === undefined) {
    throw snapshotFailure(
      "usage: bun run snapshot:test-evidence -- --output <file>"
    );
  }
  return argv[1];
}

export async function runSnapshotCli(
  argv: readonly string[] = process.argv.slice(2)
): Promise<void> {
  const output = parseSnapshotArguments(argv);
  const snapshot = await writeRepositoryTestEvidenceSnapshot(
    process.cwd(),
    output
  );
  process.stdout.write(
    `${JSON.stringify({ output, source: snapshot.source, entityCount: snapshot.entities.length })}\n`
  );
}

if (import.meta.main) {
  runSnapshotCli().catch((error) => {
    process.stderr.write(
      `${error instanceof Error ? error.message : String(error)}\n`
    );
    process.exitCode = 1;
  });
}
