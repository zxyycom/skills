import "./platform-entities.test.ts";
import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { syncTestEvidenceIndex } from "../../tools/test-evidence/src/cli.ts";
import { checkRepositoryTestEvidence } from "./check.ts";
import { repositoryTestEvidenceSource } from "./snapshot/snapshot.ts";
import { withSnapshotFixture } from "./test-fixture.ts";

const coveredId =
  "test:fdde8e71491173e027be9d2e612475a5e2e93256045a1402809f680e6e4ef4d5";
const coveredCommand = {
  "test:fixture": "node --test ./tests/covered.test.cjs"
};
const coveredEntry = "tests/covered.test.cjs";
const coveredTest = 'test("covered", () => {});';
const cacheDirectory = ".log/vibe-check/cache/test-evidence-snapshots-v1";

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
    const foreign =
      "test:a59d6f64848e46fd4b28955dde4ab690f6be7cf1fb5a0b7fa0fc9c3054d2f600";
    await withSnapshotFixture(
      coveredCommand,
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
        [coveredEntry]: [
          'const { appendFileSync } = require("node:fs");',
          'const test = require("node:test");',
          'appendFileSync("registration-trace.txt", "registered\\n");',
          coveredTest
        ].join("\n")
      },
      async (root) => {
        await writeFixtureReferences(root, [coveredId, foreign]);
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
        await writeFixtureReferences(root, [coveredId]);
        const stale = await checkRepositoryTestEvidence(root);
        assert.equal(stale.status, "error");
        assert.deepEqual(
          stale.diagnostics.map(({ code }) => code),
          ["project.case-or-index-invalid"]
        );
        for (const [references, diagnostic] of [
          [
            [coveredId, `test:${"f".repeat(64)}`],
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

test("project check rebuilds a cache entry with a mismatched source", async () => {
  await withSnapshotFixture(
    coveredCommand,
    { [coveredEntry]: `const test = require("node:test");\n${coveredTest}\n` },
    async (root) => {
      await writeFixtureReferences(root, [coveredId]);
      await syncFixtureIndex(root);
      const expected = await repositoryTestEvidenceSource(root);
      const cached = path.join(
        root,
        cacheDirectory,
        `${expected.revision}.json`
      );
      await fs.mkdir(path.dirname(cached), { recursive: true });
      await fs.writeFile(
        cached,
        JSON.stringify({
          completeness: "complete",
          entities: [],
          schemaVersion: 2,
          source: { ...expected, scopeId: "other-scope" }
        })
      );
      assert.deepEqual(await checkRepositoryTestEvidence(root), {
        diagnostics: [],
        entityCount: 1,
        status: "ok"
      });
    }
  );
});

test("project check rejects source drift without publishing an inventory", async () => {
  const input = "scripts/source-input.ts";
  const changed = "export const changed = true;\n";
  await withSnapshotFixture(
    coveredCommand,
    {
      [input]: "export const initial = true;\n",
      [coveredEntry]: [
        'const test = require("node:test");',
        `require("node:fs").writeFileSync(${JSON.stringify(input)}, ${JSON.stringify(changed)});`,
        coveredTest
      ].join("\n")
    },
    async (root) => {
      await writeFixtureReferences(root, [coveredId]);
      await syncFixtureIndex(root);
      const result = await checkRepositoryTestEvidence(root);
      assert.equal(result.status, "error");
      assert.deepEqual(
        result.diagnostics.map(({ code }) => code),
        ["project.source-drift"]
      );
      assert.equal(await fs.readFile(path.join(root, input), "utf8"), changed);
      await assert.rejects(fs.stat(path.join(root, cacheDirectory)), {
        code: "ENOENT"
      });
    }
  );
});
