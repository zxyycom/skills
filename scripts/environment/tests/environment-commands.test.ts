import assert from "node:assert/strict";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { requireSuccess, run } from "./environment-test-process.ts";
import { createRepository } from "./environment-test-repository.ts";
test("task-graph package command defaults to the main root and accepts an explicit project root", async () => {
  const tempRoot = await fs.mkdtemp(
    path.join(os.tmpdir(), "skills task launcher ")
  );
  try {
    const main = await createRepository(tempRoot, "main repository");
    const linked = path.join(tempRoot, "linked worker");
    requireSuccess(
      run("git", ["worktree", "add", "-b", "worker", linked], main),
      "git worktree add"
    );

    const launched = run(
      "bun",
      ["run", "task-graph", "--", "task", "list"],
      linked
    );
    requireSuccess(launched, "task-graph package command");
    assert.deepEqual(JSON.parse(launched.stdout) as unknown, {
      argv: ["task", "list", "--root", main],
      cwd: main
    });

    const alternate = path.join(tempRoot, "alternate project");
    for (const relativePath of [
      "docs/task-graph/task-graph-index.json",
      "skills/task-graph/scripts/task-graph.ts"
    ]) {
      const target = path.join(alternate, relativePath);
      await fs.mkdir(path.dirname(target), { recursive: true });
      await fs.copyFile(path.join(main, relativePath), target);
    }

    const launcher = path.join(linked, "scripts", "task-graph.js");
    const nested = path.join(linked, "nested invocation");
    await fs.mkdir(nested);
    const direct = run(
      process.execPath,
      [launcher, "task", "list", `--root=${path.relative(linked, alternate)}`],
      nested
    );
    requireSuccess(direct, "task-graph explicit root from a nested cwd");
    assert.deepEqual(JSON.parse(direct.stdout) as unknown, {
      argv: ["task", "list", "--root", alternate],
      cwd: alternate
    });

    for (const { args, diagnostic } of [
      { args: ["--root"], diagnostic: /--root requires a project path/u },
      {
        args: ["--root", alternate, `--root=${main}`],
        diagnostic: /--root may be specified only once/u
      },
      {
        args: ["--index", "alternate.json"],
        diagnostic: /owns --index; select another project with --root/u
      }
    ]) {
      const invalid = run(
        process.execPath,
        [launcher, "task", "list", ...args],
        nested
      );
      assert.equal(invalid.status, 1);
      assert.equal(invalid.stdout, "");
      assert.match(invalid.stderr, diagnostic);
    }
  } finally {
    await fs.rm(tempRoot, { recursive: true, force: true });
  }
});

test("task-graph package command rejects an invalid explicit project root", async () => {
  const tempRoot = await fs.mkdtemp(
    path.join(os.tmpdir(), "skills invalid task root ")
  );
  try {
    const main = await createRepository(tempRoot, "main repository");
    const linked = path.join(tempRoot, "linked worker");
    requireSuccess(
      run("git", ["worktree", "add", "-b", "worker", linked], main),
      "git worktree add"
    );
    const missingRoot = path.join(tempRoot, "missing project");
    const missing = run(
      "bun",
      ["run", "task-graph", "--", "task", "list", "--root", missingRoot],
      linked
    );
    assert.equal(missing.status, 1);
    assert.equal(missing.stdout, "");
    assert.match(missing.stderr, /selected project has no task index/u);

    const incompleteRoot = path.join(tempRoot, "incomplete project");
    await fs.mkdir(path.join(incompleteRoot, "docs", "task-graph"), {
      recursive: true
    });
    await fs.writeFile(
      path.join(incompleteRoot, "docs", "task-graph", "task-graph-index.json"),
      "{}\n",
      "utf8"
    );
    const incomplete = run(
      "bun",
      ["run", "task-graph", "--", "task", "list", "--root", incompleteRoot],
      linked
    );
    assert.equal(incomplete.status, 1);
    assert.equal(incomplete.stdout, "");
    assert.match(incomplete.stderr, /selected project has no task-graph CLI/u);
  } finally {
    await fs.rm(tempRoot, { recursive: true, force: true });
  }
});
