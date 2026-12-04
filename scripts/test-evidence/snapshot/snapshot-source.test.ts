import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { withSnapshotFixture } from "../test-fixture.ts";
import { cargoTestCommand } from "./snapshot-commands.ts";
import { runSnapshotCommand } from "./snapshot-files.ts";
import { repositoryAstGrepVersion } from "./snapshot-types.ts";
import {
  snapshotGitEnvironment,
  sourceFingerprint
} from "./snapshot-source.ts";
import { repositoryTestEvidenceSource } from "./snapshot.ts";

test("source fingerprint accepts Git tracing but rejects incomplete enumeration", async () => {
  await withSnapshotFixture(
    {},
    { "scripts/source.ts": "export {};" },
    async (root) => {
      const trace = {
        ...process.env,
        GIT_TRACE: "1",
        GIT_TRACE2_EVENT: "1"
      };
      const listed = await runSnapshotCommand(
        "git",
        ["ls-files", "-z", "--others", "--", "scripts"],
        root,
        trace
      );
      assert.equal(listed.exitCode, 0, listed.stderr);
      assert.equal(listed.stdout, "scripts/source.ts\0");
      assert.notEqual(
        listed.stderr.trim(),
        "",
        "Git tracing must exercise stderr"
      );

      const module = new URL("./snapshot-source.ts", import.meta.url).href;
      const program =
        `import { sourceFingerprint } from ${JSON.stringify(module)}; ` +
        `console.log((await sourceFingerprint(${JSON.stringify(root)})).revision);`;
      const traced = await runSnapshotCommand(
        process.execPath,
        ["-e", program],
        root,
        trace
      );
      assert.equal(traced.exitCode, 0, traced.stderr);
      assert.equal(
        traced.stdout.trim(),
        (await sourceFingerprint(root)).revision
      );

      await assert.rejects(
        sourceFingerprint(root, new Set(), async () => ({
          exitCode: 0,
          stdout: "scripts/source.ts\0",
          stderr:
            "warning: could not open directory 'scripts/hidden/': Permission denied\n"
        })),
        /git ls-files failed.*could not open directory/u
      );
    }
  );
});

test("source fingerprint rejects successful tool probes without version stdout", async () => {
  await withSnapshotFixture(
    { "test:record-rust": cargoTestCommand },
    { "tools/record-cli/Cargo.toml": "# fixture\n" },
    async (root) => {
      const tools = ["bun", "node", "cargo", "rustc"];
      const versions = new Map(
        tools.map((tool) => [tool, "fixture version\n"])
      );
      versions.set("git", "");
      for (const tool of tools) {
        await assert.rejects(
          sourceFingerprint(root, new Set(), async (command) => ({
            exitCode: 0,
            stdout:
              command === tool
                ? " \n"
                : (versions.get(command) ?? "ast-grep 0.45.1\n"),
            stderr: command === tool ? "not version stdout\n" : ""
          })),
          new RegExp(`could not fingerprint ${tool} version: empty stdout`, "u")
        );
      }
    }
  );
});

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
      const fingerprint = () =>
        sourceFingerprint(
          root,
          new Set(),
          async (command, args, cwd, environment) => {
            if (command === "git")
              return await runSnapshotCommand(command, args, cwd, environment);
            const version =
              command === "bun" || command === "node"
                ? `${command} fixture version`
                : `ast-grep ${repositoryAstGrepVersion}`;
            return { exitCode: 0, stderr: "", stdout: version };
          }
        );
      const first = await fingerprint();
      await fs.writeFile(path.join(root, unrelated), "changed unrelated\n");
      const afterUnrelated = await fingerprint();
      assert.equal(afterUnrelated.revision, first.revision);
      await fs.writeFile(path.join(root, fixture), "changed fixture\n");
      const afterFixture = await fingerprint();
      assert.notEqual(afterFixture.revision, first.revision);
    }
  );
});
