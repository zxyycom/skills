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
import { probeAstGrep } from "./snapshot-files.ts";
import {
  assertSupportedRegistrationShape,
  registrationClosures,
  registrationDefinitions
} from "./snapshot-registrations.ts";
import {
  createRepositoryTestEvidenceSnapshot,
  parseSkippedJUnit,
  parseRepositoryTestCommands,
  writeRepositoryTestEvidenceSnapshot
} from "./snapshot.ts";

import {
  provisionFixtureAstGrep,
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

test("registration scan preserves suppressed TypeScript and MTS declarations", async () => {
  await withTestCommandFixture(
    { "test:fixture": "bun test ./tests/fixture.test.ts" },
    {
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
      assert.deepEqual(await readFixtureDefinitions(root), [
        ["MTS registration", ["scripts/shared.mts"]],
        ["suppressed registration", ["scripts/suppressed.ts"]]
      ]);
    }
  );
});

async function readFixtureDefinitions(root: string) {
  await provisionFixtureAstGrep(root);
  const commands = await parseRepositoryTestCommands(root);
  const modules = new SnapshotModuleScan(root);
  const matches = await assertSupportedRegistrationShape(
    root,
    commands,
    modules
  );
  const closures = await registrationClosures(root, commands, modules);
  const definitions = await registrationDefinitions(root, closures, matches);
  assert.equal(definitions.size, 1);
  return [...(definitions.values().next().value ?? [])].sort(
    ([left], [right]) => left.localeCompare(right)
  );
}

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
            async () => ({
              exitCode: scenario.code,
              stderr: "fixture scan diagnostic\n",
              stdout: scenario.output
            })
          ),
          scenario.error
        );
      }
    }
  );
});

test("producer rejects unsupported commands and preserves exclusive outputs", async () => {
  await withTestCommandFixture(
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
    { "test:node": "node --test ./tests/node-only.test.cjs" },
    {
      "tests/node-only.test.cjs": [
        'const test = require("node:test");',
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
        "node --test ./tests/node-only.test.cjs :: tests/node-only.test.cjs > Node-only registration",
        "tests/node-only.test.cjs > Node-only registration"
      ]);
    }
  );
});

test("registration scan expands names from a finite literal matrix", async () => {
  await withTestCommandFixture(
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
      assert.deepEqual(await readFixtureDefinitions(root), [
        ["matrix blue", ["tests/matrix.test.ts"]],
        ["matrix red", ["tests/matrix.test.ts"]]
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

test("registration scan rejects suppressed nested tests", async () => {
  await withTestCommandFixture(
    { "test:nested": "bun test ./tests/nested.test.ts" },
    {
      "tests/nested.test.ts": [
        'import test from "node:test";',
        "// ast-grep-ignore",
        'test("parent", () => { test("child", () => {}); });',
        ""
      ].join("\n")
    },
    async (root) => {
      await assert.rejects(
        readFixtureDefinitions(root),
        /unsupported registration shape/u
      );
    }
  );
});
