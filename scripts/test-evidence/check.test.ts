import "./platform-entities.test.ts";
import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { syncTestEvidenceIndex } from "../../tools/test-evidence/src/cli.ts";
import { checkRepositoryTestEvidence } from "./check.ts";
import { withSnapshotFixture } from "./test-fixture.ts";

async function writeFixtureReferences(root: string, ids: readonly string[]) {
  const cases = path.join(root, "docs/test-evidence/cases");
  await fs.mkdir(cases, { recursive: true });
  const tests = [...ids]
    .sort()
    .map((id) => `- \`${id}\``)
    .join("\n");
  await fs.writeFile(
    path.join(cases, "fixture.md"),
    `### Case PROJECT-INVENTORY-FIXTURE-001: test node references\n\nTests:\n${tests}\n\nContract:\n- Each local test needs a Case.\n\nProves:\n- The project check compares the current references with its inventory.\n`
  );
}

async function syncFixtureIndex(root: string) {
  const synced = await syncTestEvidenceIndex({
    mode: "write",
    workspaceRoot: root
  });
  assert.equal(synced.status, "ok", JSON.stringify(synced));
}

test(
  "project check rechecks both directions of Case coverage on a warm inventory",
  { timeout: 15_000 },
  async () => {
    const local =
      "test:fdde8e71491173e027be9d2e612475a5e2e93256045a1402809f680e6e4ef4d5";
    const foreign =
      "test:a59d6f64848e46fd4b28955dde4ab690f6be7cf1fb5a0b7fa0fc9c3054d2f600";
    await withSnapshotFixture(
      { "test:fixture": "node --test ./tests/covered.test.cjs" },
      {
        "scripts/test-evidence/platform-entities.json": JSON.stringify({
          version: 2,
          entities: [
            {
              platform: process.platform === "win32" ? "unix" : "windows",
              locator: "cargo:test:example > conditional"
            }
          ]
        }),
        "tests/covered.test.cjs": [
          'const { appendFileSync } = require("node:fs");',
          'const test = require("node:test");',
          'appendFileSync("registration-trace.txt", "registered\\n");',
          'test("covered", () => {});'
        ].join("\n")
      },
      async (root) => {
        await writeFixtureReferences(root, [local, foreign]);
        await syncFixtureIndex(root);
        assert.deepEqual(await checkRepositoryTestEvidence(root), {
          diagnostics: [],
          entityCount: 1,
          unavailableTestIds: [foreign],
          status: "ok"
        });
        const trace = path.join(root, "registration-trace.txt");
        const cold = await fs.readFile(trace, "utf8");
        assert.match(cold, /registered/u);
        await writeFixtureReferences(root, [local]);
        const stale = await checkRepositoryTestEvidence(root);
        assert.equal(stale.status, "error");
        assert.equal(
          stale.diagnostics[0]?.code,
          "project.case-or-index-invalid"
        );
        assert.match(
          stale.diagnostics[0]?.message ?? "",
          /does not match the current state projection/u
        );
        for (const [references, diagnostic] of [
          [
            [local, `test:${"f".repeat(64)}`],
            "project.references-references-invalid"
          ],
          [[foreign], "project.entity-without-case"]
        ] as const) {
          await writeFixtureReferences(root, references);
          await syncFixtureIndex(root);
          const result = await checkRepositoryTestEvidence(root);
          assert.equal(result.status, "error", diagnostic);
          assert.deepEqual(
            result.diagnostics.map(({ code }) => code),
            [diagnostic],
            diagnostic
          );
          assert.equal(await fs.readFile(trace, "utf8"), cold, diagnostic);
        }
      }
    );
  }
);
