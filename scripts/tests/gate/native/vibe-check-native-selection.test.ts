import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { defineConfig } from "@zxyycom/vibe-check";
import { createVibeNativeChecks } from "../../../lib/vibe-gate.ts";
import {
  outcomeFor,
  runDefinition,
  withTemporaryDirectory
} from "../vibe-check-test-support.ts";

test("project secret detection scans maintained source, hooks and root configuration", async () => {
  await withTemporaryDirectory("gate-secret-selection-", async (directory) => {
    const check = createVibeNativeChecks(directory).find(
      ({ checkId }) => checkId === "secret-detection"
    );
    assert.ok(check);
    await fs.mkdir(path.join(directory, "scripts"));
    await fs.mkdir(path.join(directory, ".githooks"));
    await fs.writeFile(
      path.join(directory, "scripts/source.ts"),
      "export {};\n"
    );
    await fs.writeFile(
      path.join(directory, ".githooks/pre-commit"),
      "#!/bin/sh\nexit 0\n"
    );
    await fs.writeFile(path.join(directory, "tsconfig.json"), "{}\n");
    const passed = await runDefinition(
      defineConfig({ checks: [check] }),
      directory
    );
    assert.equal(passed.aggregate, "passed");
    const outcome = outcomeFor(passed, "secret-detection");
    assert.equal(outcome.status, "passed");
    assert.equal(outcome.data.scannedFileCount, 3);
  });
});

test("project Markdown lint reports broken maintained documents and excludes reference sources", async () => {
  await withTemporaryDirectory("gate-project-markdown-", async (directory) => {
    const check = createVibeNativeChecks(directory).find(
      ({ checkId }) => checkId === "markdown-lint"
    );
    assert.ok(check);
    for (const excluded of [
      "docs/investigations/_resources/a.md",
      "docs/investigations/_candidate.md",
      "skills/alpha/references/upstream/a.md",
      "skills/alpha/reference-original.md"
    ]) {
      await fs.mkdir(path.dirname(path.join(directory, excluded)), {
        recursive: true
      });
      await fs.writeFile(path.join(directory, excluded), "[broken]()\n");
    }
    await fs.writeFile(
      path.join(directory, "maintained.MARKDOWN"),
      "# Valid\n"
    );
    const passed = await runDefinition(
      defineConfig({ checks: [check] }),
      directory
    );
    assert.equal(passed.aggregate, "passed");
    await fs.writeFile(
      path.join(directory, "maintained.MARKDOWN"),
      "[broken]()\n"
    );
    const failed = await runDefinition(
      defineConfig({ checks: [check] }),
      directory
    );
    assert.equal(outcomeFor(failed, "markdown-lint").status, "failed");
    const data = outcomeFor(failed, "markdown-lint");
    assert.equal(data.status === "failed" && data.data.sourceFileCount, 1);
  });
});

test("project Markdown lint consumes only its receipt capability flag in incremental mode", async () => {
  await withTemporaryDirectory(
    "gate-markdown-receipt-flags-",
    async (directory) => {
      await fs.writeFile(path.join(directory, "document.md"), "[broken]()\n");
      const check = createVibeNativeChecks(directory, {
        incremental: true
      }).find(({ checkId }) => checkId === "markdown-lint");
      assert.ok(check);
      const definition = defineConfig({ checks: [check] });
      const reused = await runDefinition(definition, directory, [
        "gate-tool:repository-code"
      ]);
      assert.equal(
        outcomeFor(reused, "markdown-lint").status,
        "not-applicable"
      );
      const executed = await runDefinition(definition, directory, [
        "gate-tool:markdown-content"
      ]);
      assert.equal(outcomeFor(executed, "markdown-lint").status, "failed");
    }
  );
});

test("project Markdown links still observe non-Markdown target deletion without receipt flags", async () => {
  await withTemporaryDirectory(
    "gate-markdown-links-always-",
    async (directory) => {
      await fs.writeFile(
        path.join(directory, "document.md"),
        "[target](target.ts)\n"
      );
      await fs.writeFile(path.join(directory, "target.ts"), "export {};\n");
      const check = createVibeNativeChecks(directory, {
        incremental: true
      }).find(({ checkId }) => checkId === "markdown-link-validation");
      assert.ok(check);
      assert.equal(check.enabledByFlags, undefined);
      const definition = defineConfig({ checks: [check] });
      const before = await runDefinition(definition, directory);
      assert.equal(
        outcomeFor(before, "markdown-link-validation").status,
        "passed"
      );
      await fs.rm(path.join(directory, "target.ts"));
      const after = await runDefinition(definition, directory);
      assert.equal(
        outcomeFor(after, "markdown-link-validation").status,
        "failed"
      );
    }
  );
});
