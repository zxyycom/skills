import { randomUUID } from "node:crypto";
import fs from "node:fs/promises";
import path from "node:path";
import * as v from "valibot";
import { syncTestEvidenceIndexFromSource } from "../../tools/test-evidence/src/core-index.ts";
import { validateSnapshotReferences } from "../../tools/test-evidence/src/core-references.ts";
import {
  snapshotSchema,
  type TestEvidenceDiagnostic,
  type TestEvidenceSnapshot
} from "../../tools/test-evidence/src/core-schemas.ts";
import {
  readCases,
  type Source
} from "../../tools/test-evidence/src/core-source.ts";
import {
  collectRepositoryTestInventory,
  repositoryTestEvidenceSource,
  type RepositoryTestSnapshot
} from "./snapshot/snapshot.ts";

import {
  classifyPlatformReferences,
  readPlatformEntities
} from "./platform-entities.ts";

const snapshotMaximumBytes = 67_108_864;

type CheckDiagnostic = Readonly<{
  blocking: true;
  category: "project";
  code: string;
  message: string;
}>;

function projectDiagnostic(code: string, message: string): CheckDiagnostic {
  return { blocking: true, category: "project", code, message };
}

async function readSnapshot(filePath: string): Promise<unknown> {
  const stat = await fs.lstat(filePath);
  if (
    stat.isSymbolicLink() ||
    !stat.isFile() ||
    stat.size > snapshotMaximumBytes
  ) {
    throw new Error("snapshot input is not a bounded regular file");
  }
  return JSON.parse(
    new TextDecoder("utf-8", { fatal: true }).decode(
      await fs.readFile(filePath)
    )
  );
}

function snapshotCachePath(workspaceRoot: string, revision: string): string {
  return path.join(
    workspaceRoot,
    ".log/vibe-check/cache/test-evidence-snapshots-v1",
    `${revision}.json`
  );
}

async function readCachedSnapshot(
  workspaceRoot: string,
  revision: string
): Promise<(TestEvidenceSnapshot & { completeness: "complete" }) | null> {
  try {
    const cached = v.parse(
      snapshotSchema,
      await readSnapshot(snapshotCachePath(workspaceRoot, revision))
    );
    return cached.completeness === "complete"
      ? { ...cached, completeness: cached.completeness }
      : null;
  } catch {
    return null;
  }
}

function hasUsableInventory(
  references: ReturnType<typeof validateSnapshotReferences>
): boolean {
  // Both states mean the snapshot passed shape, source and completeness checks.
  // Missing Case references do not invalidate the inventory itself.
  return (
    references.state === "valid" || references.state === "references-invalid"
  );
}

async function publishCachedSnapshot(
  workspaceRoot: string,
  snapshot: RepositoryTestSnapshot
): Promise<void> {
  const target = snapshotCachePath(workspaceRoot, snapshot.source.revision);
  const directory = path.dirname(target);
  const temporary = path.join(
    directory,
    `.${path.basename(target)}.${process.pid}.${randomUUID()}.tmp`
  );
  try {
    await fs.mkdir(directory, { recursive: true });
    await fs.writeFile(temporary, `${JSON.stringify(snapshot, null, 2)}\n`, {
      flag: "wx"
    });
    await fs.rename(temporary, target);
  } catch {
    await fs.rm(temporary, { force: true }).catch(() => undefined);
  }
}

async function resolveInventory(
  workspaceRoot: string,
  expectedSource: Awaited<ReturnType<typeof repositoryTestEvidenceSource>>,
  cases: Source["cases"]
) {
  const cached = await readCachedSnapshot(
    workspaceRoot,
    expectedSource.revision
  );
  if (cached !== null) {
    const references = validateSnapshotReferences(
      cases,
      cached,
      expectedSource
    );
    if (hasUsableInventory(references))
      return { snapshot: cached, references, enumerationMs: null };
  }
  const started = performance.now();
  const snapshot = await collectRepositoryTestInventory(
    workspaceRoot,
    expectedSource
  );
  const enumerationMs = performance.now() - started;
  const parsed = v.safeParse(snapshotSchema, snapshot);
  const references = validateSnapshotReferences(
    cases,
    parsed.success ? parsed.output : null,
    expectedSource
  );
  return { snapshot, references, enumerationMs };
}

export type RepositoryTestEvidenceCheckResult = Readonly<{
  diagnostics: readonly CheckDiagnostic[];
  entityCount: number;
  unavailableTestIds?: readonly string[];
  status: "ok" | "error";
}>;

type InventoryTiming = Readonly<{
  fingerprintBeforeMs: number;
  fingerprintAfterMs: number;
  enumerationMs: number | null;
}>;

function caseOrIndexFailure(
  diagnostics: readonly TestEvidenceDiagnostic[]
): RepositoryTestEvidenceCheckResult {
  return {
    diagnostics: [
      projectDiagnostic(
        "project.case-or-index-invalid",
        diagnostics.map((diagnostic) => diagnostic.message).join("; ")
      )
    ],
    entityCount: 0,
    status: "error"
  };
}

function classifiedReferenceDiagnostics(
  references: readonly TestEvidenceDiagnostic[],
  classified: ReturnType<typeof classifyPlatformReferences>
): CheckDiagnostic[] {
  const diagnostics: CheckDiagnostic[] = [];
  if (classified.invalid.length) {
    diagnostics.push(
      projectDiagnostic(
        "project.references-references-invalid",
        references
          .filter(
            (diagnostic) =>
              !classified.unavailable.includes(diagnostic.testId ?? "")
          )
          .map((diagnostic) => diagnostic.message)
          .join("; ")
      )
    );
  }
  if (classified.stale.length || classified.unexpected.length) {
    diagnostics.push(
      projectDiagnostic(
        "project.platform-declaration-invalid",
        [
          ...classified.unexpected.map(
            ({ locator }) =>
              `foreign platform entity unexpectedly present: ${locator}`
          ),
          ...classified.stale.map(
            ({ locator }) =>
              `declared local platform entity missing: ${locator}`
          )
        ].join("; ")
      )
    );
  }
  return diagnostics;
}

function checkInventoryCoverage({
  snapshot,
  references,
  cases,
  platformEntities,
  platform
}: Readonly<{
  snapshot: RepositoryTestSnapshot;
  references: ReturnType<typeof validateSnapshotReferences>;
  cases: Source["cases"];
  platformEntities: Awaited<ReturnType<typeof readPlatformEntities>>;
  platform: NodeJS.Platform;
}>): RepositoryTestEvidenceCheckResult {
  const entityCount = snapshot.entities.length;
  if (!hasUsableInventory(references)) {
    return {
      diagnostics: [
        projectDiagnostic(
          `project.references-${references.state}`,
          references.diagnostics
            .map((diagnostic) => diagnostic.message)
            .join("; ")
        )
      ],
      entityCount,
      status: "error"
    };
  }
  const missing =
    references.state === "references-invalid"
      ? references.diagnostics.map((diagnostic) => diagnostic.testId ?? "")
      : [];
  const classified = classifyPlatformReferences(
    platformEntities,
    platform,
    new Set(snapshot.entities.map((entity) => entity.id)),
    missing
  );
  const diagnostics = classifiedReferenceDiagnostics(
    references.diagnostics,
    classified
  );
  if (diagnostics.length) return { diagnostics, entityCount, status: "error" };

  const referenced = new Set(cases.flatMap((entry) => entry.case.testIds));
  const uncovered = snapshot.entities
    .map((entity) => entity.id)
    .filter((id) => !referenced.has(id));
  if (uncovered.length > 0) {
    return {
      diagnostics: [
        projectDiagnostic(
          "project.entity-without-case",
          `repository test entities require a Case: ${uncovered.join(", ")}`
        )
      ],
      entityCount,
      status: "error"
    };
  }
  return {
    diagnostics: [],
    entityCount,
    ...(classified.unavailable.length
      ? { unavailableTestIds: classified.unavailable }
      : {}),
    status: "ok"
  };
}

export async function checkRepositoryTestEvidence(
  workspaceRoot: string = process.cwd(),
  reportTiming?: (timing: InventoryTiming) => void
): Promise<RepositoryTestEvidenceCheckResult> {
  const root = path.resolve(workspaceRoot);
  const source = await readCases(root);
  if (source.revision === null) return caseOrIndexFailure(source.diagnostics);
  // The index check independently confirms the Case revision before coverage uses it.
  const index = await syncTestEvidenceIndexFromSource(
    { workspaceRoot: root, mode: "check" },
    source
  );
  if (index.diagnostics.some((diagnostic) => diagnostic.blocking))
    return caseOrIndexFailure(index.diagnostics);

  try {
    const fingerprintStarted = performance.now();
    const expectedBefore = await repositoryTestEvidenceSource(root);
    const fingerprintBeforeMs = performance.now() - fingerprintStarted;
    const platformEntities = await readPlatformEntities(root);
    const { snapshot, references, enumerationMs } = await resolveInventory(
      root,
      expectedBefore,
      source.cases
    );
    const coverage = checkInventoryCoverage({
      snapshot,
      references,
      cases: source.cases,
      platformEntities,
      platform: process.platform
    });
    if (enumerationMs === null && coverage.status === "error") return coverage;

    // Recheck even a failed rebuild before trusting diagnostics about its results.
    const recheckStarted = performance.now();
    const expectedAfterCheck = await repositoryTestEvidenceSource(root);
    const fingerprintAfterMs = performance.now() - recheckStarted;
    if (expectedBefore.revision !== expectedAfterCheck.revision) {
      return {
        diagnostics: [
          projectDiagnostic(
            "project.source-drift",
            "repository source inputs changed while checking Case coverage"
          )
        ],
        entityCount: coverage.entityCount,
        status: "error"
      };
    }
    if (coverage.status === "error") return coverage;
    if (enumerationMs !== null) await publishCachedSnapshot(root, snapshot);
    reportTiming?.({ fingerprintBeforeMs, fingerprintAfterMs, enumerationMs });
    return coverage;
  } catch (error) {
    return {
      diagnostics: [
        projectDiagnostic(
          "project.snapshot-failed",
          error instanceof Error ? error.message : String(error)
        )
      ],
      entityCount: 0,
      status: "error"
    };
  }
}

function printInventoryTiming(timing: InventoryTiming): void {
  const { fingerprintBeforeMs, fingerprintAfterMs, enumerationMs } = timing;
  const status = enumerationMs === null ? "hit" : "rebuild";
  const enumeration =
    enumerationMs === null ? "skipped" : `${Math.round(enumerationMs)}ms`;
  process.stdout.write(
    `test evidence inventory cache=${status} fingerprint-before=${Math.round(fingerprintBeforeMs)}ms fingerprint-after=${Math.round(fingerprintAfterMs)}ms enumeration=${enumeration}\n`
  );
}

if (import.meta.main) {
  void checkRepositoryTestEvidence(process.cwd(), printInventoryTiming)
    .then((result) => {
      if (result.status === "ok") {
        process.stdout.write(
          `test evidence project check passed (${result.entityCount} local entities; ${result.unavailableTestIds?.length ?? 0} platform-unavailable references; tests not executed)\n`
        );
        for (const id of result.unavailableTestIds ?? [])
          process.stdout.write(`platform unavailable: ${id}\n`);
        return;
      }
      for (const diagnostic of result.diagnostics) {
        process.stderr.write(`${diagnostic.code}: ${diagnostic.message}\n`);
      }
      process.exitCode = 1;
    })
    .catch((error: unknown) => {
      process.stderr.write(
        `${error instanceof Error ? error.message : String(error)}\n`
      );
      process.exitCode = 1;
    });
}
