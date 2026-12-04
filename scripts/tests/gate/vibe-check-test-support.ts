import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineCheck, run } from "@zxyycom/vibe-check";
import type {
  CheckAggregation,
  ProjectDefinition,
  RunResult
} from "@zxyycom/vibe-check";
import {
  createGateDefinition,
  type GateDefinitionDependencies
} from "../../lib/vibe-gate.ts";

export const repositoryRoot = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../../.."
);

export const aggregateOptions: CheckAggregation = (checks) =>
  checks.length > 0 &&
  checks.every(({ outcome }) => outcome.status === "passed")
    ? "passed"
    : "failed";

export const noOutput = {
  diagnosticLogging: { enabled: false },
  machinePublication: { enabled: false },
  progressRendering: { enabled: false }
} as const;

export async function withTemporaryDirectory<T>(
  prefix: string,
  operation: (directory: string) => Promise<T>
): Promise<T> {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), prefix));
  try {
    return await operation(directory);
  } finally {
    await fs.rm(directory, { force: true, recursive: true });
  }
}

export function skillMarkdown(version: number, body: string): string {
  return [
    "---",
    "name: alpha",
    "metadata:",
    `  version: "${version}"`,
    "---",
    "",
    body,
    ""
  ].join("\n");
}

export function completed(result: RunResult) {
  if (result.kind === "completed") {
    return result;
  }
  throw new Error(
    `expected a completed Vibe result: ${JSON.stringify(result)}`
  );
}

export async function runDefinition(
  definition: ProjectDefinition,
  projectRoot: string,
  flags: readonly string[] = [],
  signal: AbortSignal = new AbortController().signal
) {
  return completed(
    await run(
      {
        ...definition,
        scheduler: {
          ...definition.scheduler,
          resourceCapacities: {
            "external-process": 3,
            "repository-scan": 2,
            ...definition.scheduler.resourceCapacities
          }
        }
      },
      {
        checkAggregation: aggregateOptions,
        flags,
        outputs: noOutput,
        checkArtifactBaseDirectory: path.join(
          projectRoot,
          ".gate-test-artifacts"
        ),
        projectRoot,
        signal
      }
    )
  );
}

export function outcomeFor(
  result: ReturnType<typeof completed>,
  checkId: string
) {
  const check = result.snapshot.checks.find(
    (candidate) => candidate.checkId === checkId
  );
  if (!check) {
    throw new Error(`missing Check outcome for ${checkId}`);
  }
  return check.outcome;
}

export function createReleaseTestDefinition(
  dependencies: GateDefinitionDependencies = {}
) {
  const definition = createGateDefinition(["release"], dependencies);
  return {
    ...definition,
    // These tests exercise dependencies and handoffs without writing history in the checkout.
    scheduler: {
      ...definition.scheduler,
      admissionPolicy: { kind: "static" as const }
    },
    checks: definition.checks.map((check) =>
      check.checkId.startsWith("release:") || check.checkId === "pack:skills"
        ? check
        : defineCheck({
            checkId: check.checkId,
            displayName: check.displayName,
            ...(check.dependsOn === undefined
              ? {}
              : { dependsOn: check.dependsOn }),
            execute: () => ({ status: "passed" as const, data: {} })
          })
    )
  };
}
