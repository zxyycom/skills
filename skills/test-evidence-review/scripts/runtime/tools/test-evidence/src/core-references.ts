/*
 * Synced TypeScript runtime; repository maintenance edits tools/test-evidence/src/core-references.ts.
 * Installed skill copies may be edited directly; updates overwrite matching files.
 * Repository: https://github.com/zxyycom/skills
 * Source path: tools/test-evidence/src/core-references.ts
 * Maintained source: https://github.com/zxyycom/skills/blob/main/tools/test-evidence/src/core-references.ts
 * Skill source directory: https://github.com/zxyycom/skills/tree/main/skills/test-evidence-review
 * Rebuild: bun run sync:test-evidence-cli
 */
import path from "node:path";
import * as v from "valibot";
import { createStateIndexRuntime } from "../../index-runtime/src/index.ts";
import {
  expectedSourceSchema,
  snapshotSchema,
  testEvidenceCaseIdSchema,
  testEvidenceIndexPath,
  testEvidenceSchemaVersion,
  type ExpectedSource,
  type TestEvidenceDiagnostic,
  type TestEvidenceSnapshot
} from "./core-schemas.ts";
import { definition } from "./core-index.ts";
import { diagnostic, fingerprint } from "./core-support.ts";
import { readCases, type Source } from "./core-source.ts";

export async function validateTestEvidenceReferences(options: {
  workspaceRoot: string;
  snapshot: unknown;
  expectedSource: ExpectedSource;
  caseIds?: readonly string[];
}) {
  const base = referenceBase(options.expectedSource);
  const source = await readCases(options.workspaceRoot);
  if (source.revision === null)
    return referenceFailure(base, "case-invalid", source.diagnostics);
  const selected = selectCases(source.cases, options.caseIds);
  if (selected === null) return invalidCaseSelection(base);
  return checkSelectedReferences(base, selected, options.snapshot);
}

function checkSelectedReferences(
  base: ReferenceBase,
  selected: Source["cases"],
  input: unknown
) {
  const parsed = v.safeParse(snapshotSchema, input);
  if (!parsed.success) return invalidSnapshot(base);
  const snapshot = parsed.output;
  const common = observedReferenceBase(base, snapshot, selected);
  const expected = v.safeParse(expectedSourceSchema, base.expectedSource);
  if (
    !expected.success ||
    !sameSnapshotSource(expected.output, snapshot.source)
  )
    return sourceMismatch(common);
  if (snapshot.completeness !== "complete") return incompleteSnapshot(common);
  return checkedReferences(common, selected, snapshot.entities);
}
type ReferenceBase = Readonly<{
  checkedCaseIds: string[];
  checkedReferenceCount: number;
  expectedSource: ExpectedSource | null;
  observedSource: ExpectedSource | null;
  schemaVersion: typeof testEvidenceSchemaVersion;
  snapshotFingerprint: string | null;
}>;
function referenceBase(expectedSource: ExpectedSource): ReferenceBase {
  return {
    schemaVersion: testEvidenceSchemaVersion,
    expectedSource: expectedSource ?? null,
    observedSource: null,
    snapshotFingerprint: null,
    checkedCaseIds: [],
    checkedReferenceCount: 0
  };
}
function referenceFailure(
  base: ReferenceBase,
  state:
    | "case-invalid"
    | "references-invalid"
    | "snapshot-incomplete"
    | "snapshot-invalid"
    | "source-mismatch",
  diagnostics: readonly ReturnType<typeof diagnostic>[]
) {
  return { ...base, status: "error" as const, state, diagnostics };
}
function invalidCaseSelection(base: ReferenceBase) {
  return referenceFailure(base, "case-invalid", [
    diagnostic(
      "case",
      "case.selection-invalid",
      "selected Case IDs must be non-empty, unique, and known"
    )
  ]);
}
function invalidSnapshot(base: ReferenceBase) {
  return referenceFailure(base, "snapshot-invalid", [
    diagnostic(
      "snapshot",
      "snapshot.invalid",
      "snapshot does not match schemaVersion 2"
    )
  ]);
}
function observedReferenceBase(
  base: ReferenceBase,
  snapshot: TestEvidenceSnapshot,
  selected: Source["cases"]
): ReferenceBase {
  return {
    ...base,
    observedSource: snapshot.source,
    snapshotFingerprint: fingerprint(JSON.stringify(snapshot)),
    checkedCaseIds: selected.map((entry) => entry.case.id)
  };
}
export function sameSnapshotSource(
  left: ExpectedSource,
  right: ExpectedSource
): boolean {
  return (
    left.projectId === right.projectId &&
    left.scopeId === right.scopeId &&
    left.revision === right.revision
  );
}
function sourceMismatch(base: ReferenceBase) {
  return referenceFailure(base, "source-mismatch", [
    diagnostic(
      "snapshot",
      "snapshot.source-mismatch",
      "snapshot source does not match expectedSource"
    )
  ]);
}
function incompleteSnapshot(base: ReferenceBase) {
  return referenceFailure(base, "snapshot-incomplete", [
    diagnostic(
      "snapshot",
      "snapshot.incomplete",
      "partial snapshots cannot validate references"
    )
  ]);
}
function checkedReferences(
  base: ReferenceBase,
  selected: Source["cases"],
  entities: TestEvidenceSnapshot["entities"]
) {
  const missing = missingCaseReferences(
    selected,
    new Set(entities.map(({ id }) => id))
  );
  if (missing.length > 0)
    return referenceFailure(base, "references-invalid", missing);
  return {
    ...base,
    status: "ok" as const,
    state: "valid" as const,
    checkedReferenceCount: selected.reduce(
      (count, entry) => count + entry.case.testIds.length,
      0
    ),
    diagnostics: []
  };
}
export function missingCaseReferences(
  selected: Source["cases"],
  known: ReadonlySet<string>
): readonly (TestEvidenceDiagnostic & { testId: string })[] {
  return selected.flatMap((entry) =>
    entry.case.testIds
      .filter((id) => !known.has(id))
      .map((testId) => ({
        blocking: true,
        category: "reference" as const,
        code: "reference.entity-missing",
        message: `${entry.case.id} references missing entity ${testId}`,
        caseId: entry.case.id,
        testId,
        path: entry.case.sourcePath
      }))
  );
}
function selectCases(
  cases: Source["cases"],
  ids: readonly string[] | undefined
) {
  if (ids === undefined) return cases;
  const selected = cases.filter((entry) => ids.includes(entry.case.id));
  return ids.length === 0 ||
    new Set(ids).size !== ids.length ||
    selected.length !== ids.length
    ? null
    : selected;
}
export async function stageTestEvidenceIndex(options: {
  workspaceRoot: string;
  caseIds: readonly string[];
}) {
  if (
    options.caseIds.length === 0 ||
    new Set(options.caseIds).size !== options.caseIds.length ||
    options.caseIds.some(
      (id) => !v.safeParse(testEvidenceCaseIdSchema, id).success
    )
  )
    return {
      status: "error" as const,
      state: "selection-invalid" as const,
      diagnostics: [
        diagnostic(
          "index",
          "index.selection-invalid",
          "stage-index requires non-empty unique Case IDs"
        )
      ]
    };
  const runtime = createStateIndexRuntime({
    definition: definition(),
    indexPath: testEvidenceIndexPath,
    root: path.resolve(options.workspaceRoot)
  });
  return await runtime.stageSelectedEntries(options.caseIds);
}
