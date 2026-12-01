import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import type { TestContext } from "node:test";
import * as v from "valibot";
import { testEvidenceStateIndexSchema } from "../src/core-schemas.ts";

export { fs, path };

export async function temporaryRoot(
  context: TestContext,
  prefix: string
): Promise<string> {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), prefix));
  // A timed-out callback can still finish after the next test has started.
  context.after(() => fs.rm(root, { recursive: true, force: true }));
  return root;
}

export async function fixture(context: TestContext): Promise<string> {
  const root = await temporaryRoot(context, "test-evidence-core-");
  await writeCaseFixture(root);
  return root;
}

export async function writeCaseFixture(root: string): Promise<void> {
  const cases = path.join(root, "docs/test-evidence/cases");
  await fs.mkdir(cases, { recursive: true });
  await fs.writeFile(
    path.join(cases, "access.md"),
    "### Case AUTH-ROLE-ACCESS-001: access is rejected\n\nTests:\n- `test:access`\n- `test:shared`\n\nTags:\n- `access-control`\n- `security`\n\nContract:\n- access requires permission\n\nProves:\n- rejection is observable\n"
  );
  await fs.writeFile(
    path.join(cases, "second.md"),
    "### Case AUTH-ROLE-ACCESS-002: shared intent\n\nTests:\n- `test:shared`\n\nContract:\n- shared behavior is stable\n\nProves:\n- result is observable\n"
  );
}

/** Decode the persisted index boundary before inspecting or deliberately mutating it. */
export function parseIndexJson(
  text: string
): v.InferOutput<typeof testEvidenceStateIndexSchema> {
  const value: unknown = JSON.parse(text);
  return v.parse(testEvidenceStateIndexSchema, value);
}
