import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import * as v from "valibot";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import {
  releaseRequiredPackageScripts,
  semanticGateChecks
} from "../../lib/vibe-gate.ts";
import { parseRepositoryTestCommands } from "../../test-evidence/snapshot/snapshot-commands.ts";
import { repositoryRoot } from "./vibe-check-test-support.ts";

const importRule = `id: catalog-import-source
language: TypeScript
rule:
  kind: string
  any:
    - inside:
        kind: import_statement
    - inside:
        kind: arguments
        inside:
          pattern: import($$$)
`;
const importMatchSchema = v.array(
  v.object({ file: v.string(), text: v.string() })
);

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
    assert.match(match.text, /^["'][^"'\\\r\n]+["']$/u);
    const file = path.posix.normalize(match.file.replaceAll("\\", "/"));
    const entries = imports.get(file) ?? [];
    entries.push(match.text.slice(1, -1));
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
    return `./${path.posix.normalize(path.posix.join(path.posix.dirname(importerPath.slice(2)), relativePath))}`;
  });
}

test("semantic Gate catalog matches its aggregate native entry points", async () => {
  const directPackageChecks = new Set<string>(releaseRequiredPackageScripts);
  const published = (await parseRepositoryTestCommands(repositoryRoot)).filter(
    ({ scriptName }) =>
      !directPackageChecks.has(scriptName) &&
      scriptName !== "test:video-artifact"
  );
  const dispatched = semanticGateChecks.flatMap(({ command }) => {
    const runner = command.command;
    if (runner === "cargo") return [];
    assert.equal(command.args[0], runner === "node" ? "--test" : "test");
    return command.args.slice(1).map((file) => ({ runner, file }));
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
});
