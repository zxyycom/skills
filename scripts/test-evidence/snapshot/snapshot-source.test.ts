import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { isolatedGitFixtureEnvironment } from "../../../tools/shared/tests/git-fixture.ts";
import { withSnapshotFixture } from "../test-fixture.ts";
import { runSnapshotCommand } from "./snapshot-files.ts";
import { repositoryAstGrepVersion } from "./snapshot-types.ts";
import { sourceFingerprint } from "./snapshot-source.ts";

test("source fingerprint rejects incomplete Git enumeration despite a successful exit", async () => {
  await assert.rejects(
    sourceFingerprint(process.cwd(), new Set(), async (command, args) => {
      assert.equal(command, "git");
      assert.ok(args.includes("ls-files"));
      return {
        exitCode: 0,
        stdout: "scripts/source.ts\0",
        stderr:
          "warning: could not open directory 'scripts/hidden/': Permission denied\n"
      };
    }),
    /git ls-files failed.*could not open directory/u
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
        ".gitignore": "/scripts/source-input.ts\n",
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
        const environment = isolatedGitFixtureEnvironment();
        // Only the fixture's own index makes this ignored source visible.
        const staged = await runSnapshotCommand(
          "git",
          [
            "-c",
            "core.autocrlf=false",
            "add",
            "-f",
            "--",
            "scripts/source-input.ts"
          ],
          root,
          environment
        );
        assert.equal(staged.exitCode, 0, staged.stderr);
        const snapshotModule = new URL("./snapshot.ts", import.meta.url);
        const inherited = await runSnapshotCommand(
          process.execPath,
          [fileURLToPath(snapshotModule), "--output", "snapshot.json"],
          root,
          {
            ...environment,
            GIT_INDEX_FILE: path.resolve(root, "..", "empty-index"),
            GIT_TRACE: "1"
          }
        );
        assert.equal(inherited.exitCode, 1, inherited.stderr);
        assert.match(
          inherited.stderr,
          /source inputs changed while collecting/u
        );
        assert.equal(inherited.stdout, "");
        assert.equal(
          await fs.readFile(path.join(root, "scripts/source-input.ts"), "utf8"),
          "export const changed = true;\n"
        );
        await assert.rejects(fs.stat(path.join(root, "snapshot.json")), {
          code: "ENOENT"
        });
      }
    );
  }
);

test("source fingerprint tracks the native Rust fixture but not unrelated Markdown", async () => {
  const fixture =
    "tools/record-cli/tests/fixtures/ignored/investigation-same.md";
  const nested = "tools/record-cli/tests/fixtures/ignored/nested/extra.md";
  const unrelated = "tools/other/tests/fixtures/unrelated.md";
  const importedSources = [
    "scripts/views/example.tsx",
    "scripts/views/example.jsx"
  ];
  const build = "tools/record-cli/target/debug/output.json";
  const delivery = "tools/record-cli/delivery/output.json";
  await withSnapshotFixture(
    {},
    {
      ".gitignore": [
        "/tools/record-cli/tests/fixtures/ignored/",
        "/tools/record-cli/target/",
        "/tools/record-cli/delivery/"
      ].join("\n"),
      [unrelated]: "other\n",
      ...Object.fromEntries(
        importedSources.map((file) => [
          file,
          "export const view = <div>initial</div>;\n"
        ])
      ),
      [build]: "{}\n",
      [delivery]: "{}\n"
    },
    async (root) => {
      const gitEnvironment = isolatedGitFixtureEnvironment();
      const fingerprint = () =>
        sourceFingerprint(root, new Set(), async (command, args, cwd) => {
          if (command === "git")
            return await runSnapshotCommand(command, args, cwd, gitEnvironment);
          const version =
            command === "bun" || command === "node"
              ? `${command} fixture version`
              : `ast-grep ${repositoryAstGrepVersion}`;
          return { exitCode: 0, stderr: "", stdout: version };
        });
      const first = await fingerprint();
      for (const file of [unrelated, build, delivery]) {
        await fs.writeFile(path.join(root, file), "changed unrelated\n");
      }
      const afterUnrelated = await fingerprint();
      assert.equal(afterUnrelated.revision, first.revision);
      await fs.mkdir(path.dirname(path.join(root, nested)), {
        recursive: true
      });
      await fs.writeFile(path.join(root, fixture), "new fixture\n");
      await fs.writeFile(path.join(root, nested), "new nested fixture\n");
      const afterFixture = await fingerprint();
      assert.notEqual(afterFixture.revision, first.revision);
      await fs.writeFile(path.join(root, nested), "changed nested fixture\n");
      let observed = await fingerprint();
      assert.notEqual(observed.revision, afterFixture.revision);
      for (const file of importedSources) {
        await fs.writeFile(
          path.join(root, file),
          "export const view = <div>changed</div>;\n"
        );
        const changed = await fingerprint();
        assert.notEqual(changed.revision, observed.revision, file);
        observed = changed;
      }
    },
    "version-only"
  );
});
