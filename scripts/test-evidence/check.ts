import { randomUUID } from "node:crypto";
import fs from "node:fs/promises";
import path from "node:path";
import * as v from "valibot";
import { readCheckedCaseCatalog } from "../../tools/test-evidence/src/core-index.ts";
import {
  missingCaseReferences,
  sameSnapshotSource
} from "../../tools/test-evidence/src/core-references.ts";
import {
  snapshotSchema,
  type TestEvidenceDiagnostic
} from "../../tools/test-evidence/src/core-schemas.ts";
import type { Source } from "../../tools/test-evidence/src/core-source.ts";
import {
  collectRepositoryTestInventory,
  repositoryTestEvidenceSource,
  type RepositoryTestSource,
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
  expected: RepositoryTestSource
): Promise<RepositoryTestSnapshot | null> {
  try {
    const cached = v.parse(
      snapshotSchema,
      await readSnapshot(snapshotCachePath(workspaceRoot, expected.revision))
    );
    return cached.completeness === "complete" &&
      sameSnapshotSource(cached.source, expected)
      ? { ...cached, completeness: "complete" }
      : null;
  } catch {
    return null;
  }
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
  missing: ReturnType<typeof missingCaseReferences>,
  classified: ReturnType<typeof classifyPlatformReferences>
): CheckDiagnostic[] {
  const diagnostics: CheckDiagnostic[] = [];
  if (classified.invalid.length) {
    const invalidIds = new Set(classified.invalid);
    diagnostics.push(
      projectDiagnostic(
        "project.references-references-invalid",
        missing
          .filter(({ testId }) => invalidIds.has(testId))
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

function checkInventoryCoverage(
  snapshot: RepositoryTestSnapshot,
  cases: Source["cases"],
  platformEntities: Awaited<ReturnType<typeof readPlatformEntities>>
): RepositoryTestEvidenceCheckResult {
  const entityCount = snapshot.entities.length;
  const observed = new Set(snapshot.entities.map(({ id }) => id));
  const missing = missingCaseReferences(cases, observed);
  const classified = classifyPlatformReferences(
    platformEntities,
    process.platform,
    observed,
    missing.map(({ testId }) => testId)
  );
  const diagnostics = classifiedReferenceDiagnostics(missing, classified);
  if (diagnostics.length) return { diagnostics, entityCount, status: "error" };

  const referenced = new Set(cases.flatMap((entry) => entry.case.testIds));
  const uncovered = [...observed].filter((id) => !referenced.has(id));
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
  const { source, diagnostics } = await readCheckedCaseCatalog(root);
  if (diagnostics.some((diagnostic) => diagnostic.blocking))
    return caseOrIndexFailure(diagnostics);

  try {
    const fingerprintStarted = performance.now();
    const expectedBefore = await repositoryTestEvidenceSource(root);
    const fingerprintBeforeMs = performance.now() - fingerprintStarted;
    const platformEntities = await readPlatformEntities(root);
    const cached = await readCachedSnapshot(root, expectedBefore);
    const started = performance.now();
    const snapshot =
      cached ?? (await collectRepositoryTestInventory(root, expectedBefore));
    const enumerationMs = cached === null ? performance.now() - started : null;

    // Finish observing the worktree before interpreting the inventory, even on failure.
    const recheckStarted = performance.now();
    const expectedAfterCheck = await repositoryTestEvidenceSource(root);
    const fingerprintAfterMs = performance.now() - recheckStarted;
    if (!sameSnapshotSource(expectedBefore, expectedAfterCheck)) {
      return {
        diagnostics: [
          projectDiagnostic(
            "project.source-drift",
            "repository source inputs changed while checking Case coverage"
          )
        ],
        entityCount: snapshot.entities.length,
        status: "error"
      };
    }
    if (cached === null && !v.is(snapshotSchema, snapshot)) {
      return {
        diagnostics: [
          projectDiagnostic(
            "project.references-snapshot-invalid",
            "snapshot does not match schemaVersion 2"
          )
        ],
        entityCount: snapshot.entities.length,
        status: "error"
      };
    }
    const coverage = checkInventoryCoverage(
      snapshot,
      source.cases,
      platformEntities
    );
    if (coverage.status === "error") return coverage;
    if (cached === null) await publishCachedSnapshot(root, snapshot);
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
