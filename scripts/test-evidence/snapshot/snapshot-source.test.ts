import assert from "node:assert/strict";
import test from "node:test";
import { withSnapshotFixture } from "../test-fixture.ts";
import { cargoTestCommand } from "./snapshot-commands.ts";
import { runSnapshotCommand } from "./snapshot-files.ts";
import { sourceFingerprint } from "./snapshot-source.ts";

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
      assert.match(listed.stderr, /trace: built-in:/u);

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
