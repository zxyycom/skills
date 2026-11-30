import "./snapshot-cargo.test.ts";
import "./snapshot-source.test.ts";
import assert from "node:assert/strict";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import {
  astGrepPatternsJson,
  parseAstGrepMatches,
  SnapshotModuleScan
} from "./snapshot-ast-scan.ts";
import { probeAstGrep, runSnapshotCommand } from "./snapshot-files.ts";
import { snapshotGitEnvironment } from "./snapshot-source.ts";
import {
  createRepositoryTestEvidenceSnapshot,
  parseSkippedJUnit,
  parseRepositoryTestCommands,
  repositoryTestEvidenceSource,
  writeRepositoryTestEvidenceSnapshot
} from "./snapshot.ts";

import {
  withSnapshotFixture,
  withTestCommandFixture
} from "../test-fixture.ts";

const fixtureTest = [
  'import test from "node:test";',
  'test("fixture registration", () => {});',
  ""
].join("\n");

test("project snapshot ast-grep preserves multiline rules and Unicode source paths", async () => {
  const directory = await fs.mkdtemp(
    path.join(os.tmpdir(), "snapshot native 中文 ")
  );
  try {
    const source = path.join(directory, "source 中文 with spaces.test.ts");
    await fs.writeFile(source, fixtureTest, "utf8");
    const { executable } = await probeAstGrep(process.cwd());
    const pattern = "test($NAME, $$$)";
    const matches = await astGrepPatternsJson(
      executable,
      directory,
      [pattern],
      [source],
      new SnapshotModuleScan(directory)
    );
    assert.deepEqual(matches.get(pattern), [
      {
        sourcePath: "source 中文 with spaces.test.ts",
        variables: { NAME: '"fixture registration"' }
      }
    ]);
  } finally {
    await fs.rm(directory, { force: true, recursive: true });
  }
});

test("ast-grep matches preserve optional and captured single variables", () => {
  const file = "tests/fixture.test.ts";
  const matches = [
    { file },
    { file, metaVariables: {} },
    { file, metaVariables: { single: {} } },
    {
      file,
      metaVariables: {
        single: { NAME: { text: '"fixture registration"' } }
      }
    }
  ];
  assert.deepEqual(
    parseAstGrepMatches(matches, process.cwd(), new Set([file])),
    [
      { sourcePath: file, variables: {} },
      { sourcePath: file, variables: {} },
      { sourcePath: file, variables: {} },
      { sourcePath: file, variables: { NAME: '"fixture registration"' } }
    ]
  );
});

test("ast-grep decoding rejects invalid match and capture shapes", () => {
  const file = "tests/fixture.test.ts";
  const inputs = [
    { value: {}, error: /result is not an array/u },
    { value: [null], error: /non-object match/u },
    { value: [{ file: "" }], error: /does not identify a source file/u },
    {
      value: [{ file: "unexpected.ts" }],
      error: /unexpected source file/u
    },
    {
      value: [{ file, metaVariables: [] }],
      error: /invalid meta variables/u
    },
    {
      value: [{ file, metaVariables: { single: null } }],
      error: /invalid single variables/u
    },
    {
      value: [{ file, metaVariables: { single: { NAME: { text: 1 } } } }],
      error: /invalid NAME variable/u
    }
  ];
  for (const { value, error } of inputs) {
    assert.throws(
      () => parseAstGrepMatches(value, process.cwd(), new Set([file])),
      error
    );
  }
});

test("repository test commands use the restricted Bun and Node forms", async () => {
  await withTestCommandFixture(
    {
      "test:bun": "bun test ./tests/bun.test.ts ./tests/second.test.ts",
      "test:node": "node --test ./tests/node.test.ts"
    },
    {
      "tests/bun.test.ts": fixtureTest,
      "tests/node.test.ts": fixtureTest,
      "tests/second.test.ts": fixtureTest
    },
    async (root) => {
      assert.deepEqual(await parseRepositoryTestCommands(root), [
        {
          files: ["./tests/bun.test.ts", "./tests/second.test.ts"],
          original: "bun test ./tests/bun.test.ts ./tests/second.test.ts",
          runner: "bun",
          scriptName: "test:bun"
        },
        {
          files: ["./tests/node.test.ts"],
          original: "node --test ./tests/node.test.ts",
          runner: "node",
          scriptName: "test:node"
        }
      ]);
    }
  );
  const invalidCommands = [
    "bun test ./tests/*.test.ts",
    "bun test ./tests/fixture.test.ts > report.xml",
    "bun test ./tests/fixture.test.ts | cat",
    "vitest run ./tests/fixture.test.ts"
  ];
  for (const command of invalidCommands) {
    await withTestCommandFixture(
      { "test:invalid": command },
      { "tests/fixture.test.ts": fixtureTest },
      async (root) => {
        await assert.rejects(
          parseRepositoryTestCommands(root),
          /unsupported command shape|explicit project-relative files|must be bun test/u
        );
      }
    );
  }
});

test("JUnit registration accepts only complete skipped reports", () => {
  const report = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<testsuites tests="1">',
    '  <testsuite tests="1">',
    '    <testcase file="scripts/example.test.ts" name="registered test" line="7">',
    "      <skipped />",
    "    </testcase>",
    "  </testsuite>",
    "</testsuites>"
  ].join("\n");
  assert.deepEqual(
    parseSkippedJUnit(report, new Set(["scripts/example.test.ts"])),
    [{ file: "scripts/example.test.ts", line: "7", name: "registered test" }]
  );
  assert.throws(
    () =>
      parseSkippedJUnit(
        report.replace("<skipped />", "<failure />"),
        new Set(["scripts/example.test.ts"])
      ),
    /failures or errors/u
  );
  assert.throws(
    () =>
      parseSkippedJUnit(
        report.replace("<skipped />", ""),
        new Set(["scripts/example.test.ts"])
      ),
    /skipped status/u
  );
  assert.throws(
    () =>
      parseSkippedJUnit(
        report.replace(
          '<testsuites tests="1">',
          '<!DOCTYPE x><testsuites tests="1">'
        ),
        new Set(["scripts/example.test.ts"])
      ),
    /DTD/u
  );
  assert.throws(
    () => parseSkippedJUnit('<testsuites tests="0" />', new Set()),
    /contains no testcases/u
  );
});

test(
  "producer preserves suppressed TypeScript and MTS registrations",
  {
    // The compatibility path launches one real ast-grep process per pattern.
    timeout: 15_000
  },
  async () => {
    await withSnapshotFixture(
      { "test:fixture": "bun test ./tests/fixture.test.ts" },
      {
        "sgconfig.yml": "ruleDirs: [./not-loaded]\n",
        "tests/fixture.test.ts":
          'import "../scripts/shared.mts";\nimport "../scripts/suppressed.ts";\n',
        "scripts/shared.mts": fixtureTest.replace(
          "fixture registration",
          "MTS registration"
        ),
        "scripts/suppressed.ts": fixtureTest.replace(
          'test("fixture registration"',
          '// ast-grep-ignore\ntest("suppressed registration"'
        )
      },
      async (root) => {
        const snapshot = await createRepositoryTestEvidenceSnapshot({
          workspaceRoot: root
        });
        assert.deepEqual(snapshot.entities.map(({ name }) => name).sort(), [
          "MTS registration",
          "suppressed registration"
        ]);
        assert.ok(
          snapshot.entities.some(({ locators }) =>
            locators.includes("scripts/shared.mts > MTS registration")
          )
        );
        assert.ok(
          snapshot.entities.some(({ locators }) =>
            locators.includes("scripts/suppressed.ts > suppressed registration")
          )
        );
      }
    );
  }
);

test("producer rejects unidentified multi-rule matches and failed scan commands", async () => {
  await withTestCommandFixture(
    {},
    { "tests/fixture.test.ts": fixtureTest },
    async (root) => {
      const source = path.join(root, "tests/fixture.test.ts");
      const modules = new SnapshotModuleScan(root);
      for (const scenario of [
        {
          code: 0,
          output: JSON.stringify([
            { file: "tests/fixture.test.ts", ruleId: "unknown" }
          ]),
          error: /unexpected rule ID/u
        },
        {
          code: 1,
          output: "[]",
          error: /ast-grep scan failed.*fixture scan diagnostic/u
        }
      ]) {
        await assert.rejects(
          astGrepPatternsJson(
            process.execPath,
            root,
            ["test($NAME, $$$)"],
            [source],
            modules,
            async (executable, _args, cwd) =>
              await runSnapshotCommand(
                executable,
                [
                  "-e",
                  `process.stdout.write(${JSON.stringify(scenario.output)}); process.stderr.write("fixture scan diagnostic\\n"); process.exitCode = ${scenario.code};`
                ],
                cwd
              )
          ),
          scenario.error
        );
      }
    }
  );
});

test(
  "producer excludes its requested in-workspace snapshot output from source inputs",
  {
    // Independent source discovery and the real snapshot publication pipeline.
    timeout: 12_000
  },
  async () => {
    await withSnapshotFixture(
      { "test:fixture": "bun test ./tests/fixture.test.ts" },
      {
        "scripts/fixture-source.ts": "export const fixture = true;\n",
        "tests/fixture.test.ts": fixtureTest
      },
      async (root) => {
        const output = "scripts/snapshot-output.json";
        const expected = await repositoryTestEvidenceSource(root, {
          outputPath: output
        });
        await assert.rejects(
          createRepositoryTestEvidenceSnapshot({
            expectedSource: { ...expected, scopeId: "different-scope" },
            workspaceRoot: root
          }),
          /expected source does not match the repository source scope/u
        );
        const snapshot = await writeRepositoryTestEvidenceSnapshot(
          root,
          output,
          {
            expectedSource: expected
          }
        );
        assert.equal(snapshot.source.revision, expected.revision);
        const parsed = JSON.parse(
          await fs.readFile(path.join(root, output), "utf8")
        ) as { source: { revision: string } };
        assert.equal(parsed.source.revision, expected.revision);
      }
    );
  }
);

test("producer rejects unsupported commands and preserves exclusive outputs", async () => {
  await withSnapshotFixture(
    {
      "test:fixture": "bun test ./tests/fixture.test.ts",
      "test:unsupported": "bun test --watch ./tests/fixture.test.ts"
    },
    { "tests/fixture.test.ts": fixtureTest },
    async (root) => {
      await assert.rejects(
        createRepositoryTestEvidenceSnapshot({ workspaceRoot: root }),
        /unsupported|explicit project-relative/u
      );
      const output = path.join(root, "snapshot.json");
      await fs.writeFile(output, "existing\n", "utf8");
      await assert.rejects(
        writeRepositoryTestEvidenceSnapshot(root, output),
        /exclusive snapshot output/u
      );
      assert.equal(await fs.readFile(output, "utf8"), "existing\n");
    }
  );
});

test("producer registers Node-targeted files through Bun without changing their selector", async () => {
  await withSnapshotFixture(
    { "test:node": "node --test ./tests/node-only.test.ts" },
    {
      "tests/node-only.test.ts": [
        'import test from "node:test";',
        'test("Node-only registration", () => {});',
        ""
      ].join("\n")
    },
    async (root) => {
      const snapshot = await createRepositoryTestEvidenceSnapshot({
        workspaceRoot: root
      });
      assert.equal(snapshot.entities.length, 1);
      assert.deepEqual(snapshot.entities[0]?.locators, [
        "node --test ./tests/node-only.test.ts :: tests/node-only.test.ts > Node-only registration",
        "tests/node-only.test.ts > Node-only registration"
      ]);
    }
  );
});

test("producer collects a finite literal matrix with dynamic registered names", async () => {
  await withSnapshotFixture(
    { "test:matrix": "bun test ./tests/matrix.test.ts" },
    {
      "tests/matrix.test.ts": [
        'import test from "node:test";',
        'for (const flavor of ["red", "blue"]) {',
        "  test(`matrix ${flavor}`, () => {});",
        "}",
        ""
      ].join("\n")
    },
    async (root) => {
      const snapshot = await createRepositoryTestEvidenceSnapshot({
        workspaceRoot: root
      });
      assert.deepEqual(snapshot.entities.map((entity) => entity.name).sort(), [
        "matrix blue",
        "matrix red"
      ]);
    }
  );
});

test("producer merges duplicate registrations from distinct test containers", async () => {
  await withSnapshotFixture(
    {
      "test:first": "bun test ./tests/shared.test.ts",
      "test:second": "bun test ./tests/shared.test.ts"
    },
    { "tests/shared.test.ts": fixtureTest },
    async (root) => {
      const snapshot = await createRepositoryTestEvidenceSnapshot({
        workspaceRoot: root
      });
      assert.equal(snapshot.entities.length, 1);
      assert.deepEqual(snapshot.entities[0]?.locators, [
        'bun test --test-name-pattern="^fixture registration$" ./tests/shared.test.ts',
        "bun test ./tests/shared.test.ts :: tests/shared.test.ts > fixture registration",
        "tests/shared.test.ts > fixture registration"
      ]);
    }
  );
});

test("producer keeps command-local registrations across shared cyclic imports", async () => {
  await withSnapshotFixture(
    {
      "test:first": "bun test ./tests/first.test.ts",
      "test:second": "bun test ./tests/second.test.ts"
    },
    {
      "tests/first.test.ts": [
        'import "../scripts/shared";',
        'import test from "node:test";',
        'test("command-local registration", () => {});'
      ].join("\n"),
      "tests/second.test.ts": [
        'import "../scripts/shared";',
        'import test from "node:test";',
        'test("command-local registration", () => {});'
      ].join("\n"),
      "scripts/shared.ts": [
        'import "./cycle.ts";',
        'import test from "node:test";',
        'test("shared registration", () => {});'
      ].join("\n"),
      "scripts/cycle.ts": 'import "./shared.ts";\n'
    },
    async (root) => {
      const snapshot = await createRepositoryTestEvidenceSnapshot({
        workspaceRoot: root
      });
      assert.equal(snapshot.entities.length, 3);
      const directLocators = snapshot.entities.flatMap(({ locators }) =>
        locators.filter((locator) => !locator.startsWith("bun test "))
      );
      assert.deepEqual(directLocators.sort(), [
        "scripts/shared.ts > shared registration",
        "tests/first.test.ts > command-local registration",
        "tests/second.test.ts > command-local registration"
      ]);
      const shared = snapshot.entities.find(
        ({ name }) => name === "shared registration"
      );
      assert.ok(
        shared?.locators.some((locator) =>
          locator.includes("./tests/first.test.ts ::")
        )
      );
      assert.ok(
        shared?.locators.some((locator) =>
          locator.includes("./tests/second.test.ts ::")
        )
      );
    }
  );
});

test(
  "producer refreshes shared import facts for each snapshot invocation",
  {
    // Two complete snapshots each perform two real Bun registrations.
    timeout: 15_000
  },
  async () => {
    await withSnapshotFixture(
      {
        "test:first": "bun test ./tests/first.test.ts",
        "test:second": "bun test ./tests/second.test.ts"
      },
      {
        "tests/first.test.ts": 'import "../scripts/shared.ts";\n',
        "tests/second.test.ts": 'import "../scripts/shared.ts";\n',
        "scripts/shared.ts": 'import "./initial.ts";\n',
        "scripts/initial.ts": fixtureTest
      },
      async (root) => {
        const before = await createRepositoryTestEvidenceSnapshot({
          workspaceRoot: root
        });
        await fs.writeFile(
          path.join(root, "scripts/added.ts"),
          fixtureTest.replace("fixture registration", "added registration")
        );
        await fs.writeFile(
          path.join(root, "scripts/shared.ts"),
          'import "./added";\n'
        );
        const after = await createRepositoryTestEvidenceSnapshot({
          workspaceRoot: root
        });
        assert.deepEqual(
          before.entities.map(({ name }) => name),
          ["fixture registration"]
        );
        assert.deepEqual(
          after.entities.map(({ name }) => name),
          ["added registration"]
        );
        assert.ok(
          after.entities[0]?.locators.includes(
            "scripts/added.ts > added registration"
          )
        );
        assert.notEqual(before.source.revision, after.source.revision);
      }
    );
  }
);

test(
  "producer refuses dynamic names, nested registrations, missing reports, and registration failures",
  {
    // Four independent launches of the real registration pipeline.
    timeout: 15_000
  },
  async () => {
    const failures = [
      {
        expected: /must map to exactly one static test declaration/u,
        files: {
          "tests/dynamic.test.ts": [
            'import test from "node:test";',
            'const name = "dynamic registration";',
            "test(name, () => {});",
            ""
          ].join("\n")
        },
        scripts: { "test:dynamic": "bun test ./tests/dynamic.test.ts" }
      },
      {
        expected: /unsupported registration shape/u,
        files: {
          "tests/nested.test.ts": [
            'import test from "node:test";',
            "// ast-grep-ignore",
            'test("parent", () => { test("child", () => {}); });',
            ""
          ].join("\n")
        },
        scripts: { "test:nested": "bun test ./tests/nested.test.ts" }
      },
      {
        expected: /did not publish a JUnit report/u,
        files: { "tests/empty.test.ts": 'import test from "node:test";\n' },
        scripts: { "test:empty": "bun test ./tests/empty.test.ts" }
      },
      {
        expected: /Bun registration failed/u,
        files: {
          "tests/broken.test.ts": 'throw new Error("registration failure");\n'
        },
        scripts: { "test:broken": "bun test ./tests/broken.test.ts" }
      }
    ] as const;
    for (const fixture of failures) {
      await withSnapshotFixture(
        fixture.scripts,
        fixture.files,
        async (root) => {
          await assert.rejects(
            createRepositoryTestEvidenceSnapshot({ workspaceRoot: root }),
            fixture.expected
          );
        }
      );
    }
  }
);

test(
  "producer refuses to publish after a registration mutates source inputs",
  {
    // Retains both independent fingerprints around the real mutating child.
    timeout: 12_000
  },
  async () => {
    await withSnapshotFixture(
      { "test:drift": "bun test ./tests/drift.test.ts" },
      {
        ".gitignore": "/scripts/external-index-only.ts\n",
        "scripts/external-index-only.ts": "export const foreign = true;\n",
        "scripts/source-input.ts": "export const initial = true;\n",
        "tests/drift.test.ts": [
          'import fs from "node:fs";',
          'import test from "node:test";',
          'fs.writeFileSync("scripts/source-input.ts", "export const changed = true;\\n");',
          'test("registration detects drift", () => {});',
          ""
        ].join("\n")
      },
      async (root) => {
        const gitDir = path.join(root, ".git");
        const localIndex = path.join(gitDir, "index");
        const externalIndex = path.resolve(root, "..", "external-index");
        const target = "scripts/source-input.ts";
        const environment = await snapshotGitEnvironment(root);
        const fixtureGit = async (index: string, args: string[]) => {
          const result = await runSnapshotCommand(
            "git",
            [
              `--git-dir=${gitDir}`,
              `--work-tree=${root}`,
              "-c",
              "core.autocrlf=false",
              ...args
            ],
            root,
            { ...environment, GIT_INDEX_FILE: index }
          );
          assert.equal(result.exitCode, 0, result.stderr);
          return result.stdout;
        };
        await fixtureGit(localIndex, ["add", "--", target]);
        await fixtureGit(externalIndex, [
          "add",
          "-f",
          "--",
          "scripts/external-index-only.ts"
        ]);
        const listTarget = async (index: string, kind: string) =>
          await fixtureGit(index, [
            "ls-files",
            "-z",
            "--exclude-standard",
            kind,
            "--",
            target
          ]);
        assert.equal(await listTarget(localIndex, "--cached"), `${target}\0`);
        assert.equal(await listTarget(localIndex, "--others"), "");
        assert.equal(
          await listTarget(externalIndex, "--others"),
          `${target}\0`
        );

        const expected = await repositoryTestEvidenceSource(root);
        const snapshotModule = new URL("./snapshot.ts", import.meta.url).href;
        const program = [
          `import { createRepositoryTestEvidenceSnapshot, repositoryTestEvidenceSource } from ${JSON.stringify(snapshotModule)};`,
          "const workspaceRoot = process.cwd();",
          "const expectedSource = await repositoryTestEvidenceSource(workspaceRoot);",
          "console.log(expectedSource.revision);",
          "await createRepositoryTestEvidenceSnapshot({ workspaceRoot, expectedSource });"
        ].join("\n");
        const inherited = await runSnapshotCommand(
          process.execPath,
          ["-e", program],
          root,
          { ...environment, GIT_INDEX_FILE: externalIndex }
        );
        assert.equal(
          inherited.stdout.trim(),
          expected.revision,
          inherited.stderr
        );
        assert.equal(inherited.exitCode, 1, inherited.stderr);
        assert.match(
          inherited.stderr,
          /source inputs changed while collecting/u
        );
      }
    );
  }
);

test("source fingerprint tracks the native Rust fixture but not unrelated Markdown", async () => {
  const fixture = "tools/record-cli/tests/fixtures/investigation-same.md";
  const unrelated = "tools/other/tests/fixtures/unrelated.md";
  await withSnapshotFixture(
    {},
    { [fixture]: "first\n", [unrelated]: "other\n" },
    async (root) => {
      const first = await repositoryTestEvidenceSource(root);
      await fs.writeFile(path.join(root, unrelated), "changed unrelated\n");
      const afterUnrelated = await repositoryTestEvidenceSource(root);
      assert.equal(afterUnrelated.revision, first.revision);
      await fs.writeFile(path.join(root, fixture), "changed fixture\n");
      const afterFixture = await repositoryTestEvidenceSource(root);
      assert.notEqual(afterFixture.revision, first.revision);
    }
  );
});
