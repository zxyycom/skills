import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import * as v from "valibot";
import {
  createGateDefinition,
  releaseRequiredPackageScripts,
  semanticGateChecks
} from "../../lib/vibe-gate.ts";
import { parseRepositoryTestCommands } from "../../test-evidence/snapshot/snapshot-commands.ts";
import { observeGateActivation } from "./cli/vibe-check-cli-test-support.ts";
import {
  repositoryRoot,
  runDefinition,
  withTemporaryDirectory
} from "./vibe-check-test-support.ts";

// Test aggregators register leaves through top-level imports, not nested calls.
const importRule = `id: catalog-import-source
language: TypeScript
rule:
  kind: string
  any:
    - inside:
        kind: import_statement
        field: source
        not:
          any:
            - pattern:
                context: 'import type $BINDING from "$SOURCE"'
                selector: import_statement
                strictness: smart
            - pattern:
                context: "import type $BINDING from '$SOURCE'"
                selector: import_statement
                strictness: smart
        inside:
          kind: program
    - inside:
        kind: arguments
        inside:
          pattern: import($$$)
          inside:
            kind: await_expression
            inside:
              kind: expression_statement
              inside:
                kind: program
`;
const importMatchSchema = v.array(
  v.object({ file: v.string(), text: v.string() })
);
const commandSchema = v.object({
  executable: v.string(),
  arguments: v.array(v.string())
});

function isTestLeaf(file: string): boolean {
  return /\.test\.(?:ts|[cm]?js)$/u.test(file);
}

function collectCatalogImports(
  files: readonly string[]
): ReadonlyMap<string, readonly string[]> {
  const output = execFileSync(
    path.join(
      repositoryRoot,
      "node_modules/@ast-grep/cli",
      process.platform === "win32" ? "ast-grep.exe" : "ast-grep"
    ),
    ["scan", "--inline-rules", importRule, "--json=compact", ...files],
    {
      cwd: repositoryRoot,
      encoding: "utf8",
      timeout: 10_000,
      maxBuffer: 8 * 1024 * 1024,
      windowsHide: true
    }
  );
  const matches = v.parse(importMatchSchema, JSON.parse(output) as unknown);
  const imports = new Map<string, string[]>();
  for (const match of matches) {
    const source = match.text.slice(1, -1);
    if (!isTestLeaf(source)) continue;
    assert.match(match.text, /^["'][^"'\\\r\n]+["']$/u);
    const file = path.posix.normalize(match.file.replaceAll("\\", "/"));
    const entries = imports.get(file) ?? [];
    entries.push(source);
    imports.set(file, entries);
  }
  return imports;
}

function importedTestFiles(
  imports: ReadonlyMap<string, readonly string[]>,
  importerPath: string
): readonly string[] {
  const entries = imports.get(path.posix.normalize(importerPath));
  assert.ok(entries?.length, `${importerPath} imports no tests`);
  return entries.map((relativePath) => {
    assert.ok(relativePath.startsWith("."), importerPath);
    return `./${path.posix.join(path.posix.dirname(importerPath), relativePath)}`;
  });
}

async function assertEagleScopeRouting(eagleFiles: readonly string[]) {
  const acl = "./tools/record-cli/tests/fixtures/eagle-settings-acl.test.cjs";
  assert.ok(eagleFiles.includes(acl));
  await withTemporaryDirectory("gate-eagle-routing-", async (directory) => {
    for (const scope of ["eagle-companion", "eagle-settings-acl"] as const) {
      const definition = createGateDefinition([], {
        scope: "selected",
        selectionScopes: [scope]
      });
      const executed: string[] = [];
      const result = await runDefinition(
        observeGateActivation(definition, executed),
        directory,
        [`gate-tool:${scope}`]
      );
      assert.equal(result.aggregate, "passed", scope);
      const selectedEagleFiles = definition.checks.flatMap((check) => {
        if (
          !check.checkId.startsWith("test:eagle-companion:") ||
          !executed.includes(check.checkId)
        )
          return [];
        const { executable, arguments: args } = v.parse(
          commandSchema,
          check.options
        );
        assert.equal(executable, "node", check.checkId);
        assert.equal(args[0], "--test", check.checkId);
        return args.slice(1);
      });
      const expected =
        scope === "eagle-settings-acl"
          ? [acl]
          : eagleFiles.filter((file) => file !== acl);
      assert.deepEqual(
        selectedEagleFiles.toSorted(),
        expected.toSorted(),
        scope
      );
    }
  });
}

test("semantic Gate catalog matches its aggregate native entry points", async () => {
  const directPackageChecks = new Set<string>(releaseRequiredPackageScripts);
  const published = (await parseRepositoryTestCommands(repositoryRoot)).filter(
    ({ scriptName }) =>
      !directPackageChecks.has(scriptName) &&
      scriptName !== "test:video-artifact"
  );
  const optionsByCheckId = new Map(
    createGateDefinition().checks.map(({ checkId, options }) => [
      checkId,
      options
    ])
  );
  const dispatched = semanticGateChecks.flatMap(({ checkId, command }) => {
    if (command.command === "cargo") return [];
    const { executable: runner, arguments: args } = v.parse(
      commandSchema,
      optionsByCheckId.get(checkId)
    );
    assert.ok(runner === "bun" || runner === "node", checkId);
    assert.equal(args[0], runner === "node" ? "--test" : "test", checkId);
    assert.ok(args.length > 1, `${checkId} has no test targets`);
    return args.slice(1).map((file) => ({ runner, file }));
  });
  const aggregates = published.flatMap(({ files }) =>
    files.filter((file) => file.endsWith("/tests/run.ts"))
  );
  const wrappers = dispatched
    .map(({ file }) => file)
    .filter((file) => file.includes("/checks/"));
  const imports = collectCatalogImports([...aggregates, ...wrappers]);
  const expected = published.flatMap(({ runner, files }) =>
    files.flatMap((file) => {
      const leaves = aggregates.includes(file)
        ? importedTestFiles(imports, file)
        : [file];
      // External MCP/SSH integration and the explicit video ZIP have separate acceptance entries.
      return leaves
        .filter(
          (leaf) =>
            !leaf.startsWith(
              "./tools/mcpshell-workspace-bridge/tests/integration/"
            )
        )
        .map((leaf) => `${runner} ${leaf}`);
    })
  );
  const actual = dispatched.flatMap(({ runner, file }) =>
    (wrappers.includes(file) ? importedTestFiles(imports, file) : [file]).map(
      (leaf) => ({ runner, leaf })
    )
  );
  for (const { leaf } of actual)
    await fs.access(path.join(repositoryRoot, leaf));
  const entries = actual.map(({ runner, leaf }) => `${runner} ${leaf}`);
  assert.equal(
    new Set(entries).size,
    entries.length,
    "duplicate semantic test entry"
  );
  assert.deepEqual(entries.sort(), expected.sort());
  await assertEagleScopeRouting(
    published.flatMap(({ scriptName, files }) =>
      scriptName === "test:eagle-companion" ? files : []
    )
  );
});
