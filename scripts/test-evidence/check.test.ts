import "./platform-entities.test.ts";
import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { syncTestEvidenceIndex } from "../../tools/test-evidence/src/cli.ts";
import { checkRepositoryTestEvidence } from "./check.ts";
import type { RepositoryTestEntity } from "./snapshot/snapshot-types.ts";
import { repositoryTestEvidenceSource } from "./snapshot/snapshot.ts";
import { withSnapshotFixture } from "./test-fixture.ts";

// Fixture identities do not come from the project checker or registry reader.
const coveredTestId =
  "test:4b0b14e831ed5fb40529817e692e0fd917e721ed6a2eb1a1d773f0f394de4629";
const uncoveredTestId =
  "test:881fbc89d1e01c14ca1b5068e5fba8c861cff447344873be845d795d25dcc9f8";
const cargoCommonTestId =
  "test:db060021e12c27448735104575f28691a31ada6ce019c3abc0072d5963b7352f";
const cargoConditionalTestId =
  "test:ec0fa13f2c8eba2d3a27e739f712e73dcf23551f842174de06e204a5d6431f66";

function fixtureEntity(
  id: string,
  name: string,
  locator: string
): RepositoryTestEntity {
  return { id, name, locators: [`${locator} > ${name}`] };
}

async function writeFixtureInventory(
  root: string,
  entities: readonly RepositoryTestEntity[]
) {
  const source = await repositoryTestEvidenceSource(root);
  const cache = path.join(
    root,
    ".log/vibe-check/cache/test-evidence-snapshots-v1"
  );
  await fs.mkdir(cache, { recursive: true });
  await fs.writeFile(
    path.join(cache, `${source.revision}.json`),
    JSON.stringify({
      completeness: "complete",
      entities: [...entities].sort((left, right) =>
        left.id.localeCompare(right.id)
      ),
      schemaVersion: 2,
      source
    })
  );
}

test(
  "project check rejects a registered test without a Case",
  {
    timeout: 15_000
  },
  async () => {
    // No test commands can rediscover the two supplied entities.
    await withSnapshotFixture({}, {}, async (root) => {
      await writeFixtureInventory(root, [
        fixtureEntity(coveredTestId, "covered", "tests/covered.test.ts"),
        fixtureEntity(uncoveredTestId, "uncovered", "tests/uncovered.test.ts")
      ]);
      await writeFixtureReferences(root, [coveredTestId]);
      const result = await checkRepositoryTestEvidence(root);
      assert.equal(result.status, "error");
      assert.equal(result.entityCount, 2);
      assert.deepEqual(
        result.diagnostics.map((diagnostic) => diagnostic.code),
        ["project.entity-without-case"]
      );
      await writeFixtureReferences(root, [coveredTestId, uncoveredTestId]);
      assert.deepEqual(await checkRepositoryTestEvidence(root), {
        diagnostics: [],
        entityCount: 2,
        status: "ok"
      });
    });
  }
);

async function writeFixtureReferences(root: string, ids: readonly string[]) {
  const cases = path.join(root, "docs/test-evidence/cases");
  await fs.mkdir(cases, { recursive: true });
  const tests = [...ids]
    .sort()
    .map((id) => `- \`${id}\``)
    .join("\n");
  await fs.writeFile(
    path.join(cases, "fixture.md"),
    `### Case PROJECT-INVENTORY-FIXTURE-001: test node references\n\nTests:\n${tests}\n\nContract:\n- Case references identify test nodes.\n\nProves:\n- The checker evaluates this set of references.\n`
  );
  const synced = await syncTestEvidenceIndex({
    mode: "write",
    workspaceRoot: root
  });
  assert.equal(synced.status, "ok", JSON.stringify(synced));
}

test(
  "project check reports foreign references but blocks unknown ones",
  {
    // One cold registration, followed by changed Case references on the warm path.
    timeout: 15_000
  },
  async () => {
    const foreignPlatform = process.platform === "win32" ? "unix" : "windows";
    const name = "conditional";
    const id =
      "test:a59d6f64848e46fd4b28955dde4ab690f6be7cf1fb5a0b7fa0fc9c3054d2f600";

    await withSnapshotFixture(
      { "test:fixture": "bun test ./tests/covered.test.ts" },
      {
        "tests/covered.test.ts": [
          'import { appendFileSync } from "node:fs";',
          'import test from "node:test";',
          'appendFileSync("registration-trace.txt", "registered\\n");',
          'test("covered", () => {});'
        ].join("\n")
      },
      async (root) => {
        const registryPath = path.join(
          root,
          "scripts/test-evidence/platform-entities.json"
        );
        await fs.mkdir(path.dirname(registryPath), { recursive: true });
        await fs.writeFile(
          registryPath,
          JSON.stringify({
            version: 2,
            entities: [
              {
                platform: foreignPlatform,
                locator: `cargo:test:example > ${name}`
              }
            ]
          })
        );
        await writeFixtureReferences(root, [coveredTestId, id]);
        const result = await checkRepositoryTestEvidence(root);
        assert.equal(result.status, "ok", JSON.stringify(result));
        assert.deepEqual(result.unavailableTestIds, [id]);
        const trace = path.join(root, "registration-trace.txt");
        const coldRegistrations = await fs.readFile(trace, "utf8");
        assert.match(coldRegistrations, /registered/u);

        await writeFixtureReferences(root, [
          coveredTestId,
          `test:${"f".repeat(64)}`
        ]);
        const invalid = await checkRepositoryTestEvidence(root);
        assert.equal(invalid.status, "error");
        assert.equal(
          invalid.diagnostics[0]?.code,
          "project.references-references-invalid"
        );
        assert.equal(await fs.readFile(trace, "utf8"), coldRegistrations);
      }
    );
  }
);

test(
  "project check catches missing and wrongly assigned Cargo declarations",
  {
    timeout: 15_000
  },
  async () => {
    const platform = process.platform === "win32" ? "windows" : "unix";
    const otherPlatform = platform === "unix" ? "windows" : "unix";
    const registry = "scripts/test-evidence/platform-entities.json";
    const decl = (target: typeof platform) =>
      JSON.stringify({
        version: 2,
        entities: [
          { platform: target, locator: "cargo:lib:record_cli > conditional" }
        ]
      });
    const common = fixtureEntity(
      cargoCommonTestId,
      "common",
      "cargo:lib:record_cli"
    );
    const conditional = fixtureEntity(
      cargoConditionalTestId,
      "conditional",
      "cargo:lib:record_cli"
    );
    await withSnapshotFixture(
      {},
      { [registry]: decl(platform) },
      async (root) => {
        await writeFixtureReferences(root, [
          cargoCommonTestId,
          cargoConditionalTestId
        ]);
        await writeFixtureInventory(root, [common, conditional]);
        assert.deepEqual(await checkRepositoryTestEvidence(root), {
          diagnostics: [],
          entityCount: 2,
          status: "ok"
        });
        await fs.writeFile(path.join(root, registry), decl(otherPlatform));
        await writeFixtureInventory(root, [common, conditional]);
        const unexpected = await checkRepositoryTestEvidence(root);
        assert.equal(unexpected.status, "error");
        assert.equal(
          unexpected.diagnostics[0]?.code,
          "project.platform-declaration-invalid"
        );
        assert.match(
          unexpected.diagnostics[0]?.message ?? "",
          /foreign platform entity unexpectedly present: cargo:lib:record_cli > conditional/u
        );

        await fs.writeFile(path.join(root, registry), decl(platform));
        await writeFixtureInventory(root, [common]);
        const stale = await checkRepositoryTestEvidence(root);
        assert.equal(stale.status, "error");
        assert.match(
          stale.diagnostics.find(
            ({ code }) => code === "project.platform-declaration-invalid"
          )?.message ?? "",
          /declared local platform entity missing: cargo:lib:record_cli > conditional/u
        );
      }
    );
  }
);

test(
  "project check rejects ignored Cargo source drift on a cached snapshot",
  {
    timeout: 15_000
  },
  async () => {
    await withSnapshotFixture(
      {},
      {
        ".gitignore": "tools/record-cli/ignored.rs\n",
        "tools/record-cli/src/lib.rs": "fn fixture() {}\n"
      },
      async (root) => {
        const ignored = path.join(root, "tools/record-cli/ignored.rs");
        await fs.writeFile(ignored, "fn before() {}\n");
        await writeFixtureReferences(root, [coveredTestId]);
        await writeFixtureInventory(root, [
          fixtureEntity(coveredTestId, "covered", "tests/covered.test.ts")
        ]);
        const read = fs.readFile;
        const descriptor = Object.getOwnPropertyDescriptor(fs, "readFile")!;
        let changed = false;
        Object.defineProperty(fs, "readFile", {
          ...descriptor,
          value: async (...args: Parameters<typeof fs.readFile>) => {
            const bytes = await read(...args);
            if (
              !changed &&
              typeof args[0] === "string" &&
              args[0] === ignored
            ) {
              changed = true;
              await fs.writeFile(ignored, "fn after() {}\n");
            }
            return bytes;
          }
        });
        try {
          const result = await checkRepositoryTestEvidence(root);
          assert.equal(changed, true, "drift was not injected");
          assert.equal(result.status, "error", JSON.stringify(result));
          assert.equal(result.diagnostics[0]?.code, "project.source-drift");
        } finally {
          Object.defineProperty(fs, "readFile", descriptor);
        }
      }
    );
  }
);
