import assert from "node:assert/strict";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { requireSuccess, run } from "./environment-test-process.ts";
import {
  createRepository,
  repositoryHookNames
} from "./environment-test-repository.ts";
import {
  createFakeToolPath,
  environmentWith,
  runEnvironment
} from "./environment-test-tools.ts";

test("environment check reports missing repository setup without writing it", async () => {
  const tempRoot = await fs.mkdtemp(
    path.join(os.tmpdir(), "skills environment check $fixture's ")
  );
  try {
    const root = await createRepository(tempRoot, "unchecked repository");
    const commandLogPath = path.join(tempRoot, "tool-calls.log");
    const fakeTools = await createFakeToolPath(tempRoot, { commandLogPath });
    const configBefore = run(
      "git",
      ["config", "--local", "--list"],
      root
    ).stdout;
    const modesBefore = await Promise.all(
      repositoryHookNames.map(
        async (hookName) =>
          (await fs.stat(path.join(root, ".githooks", hookName))).mode
      )
    );

    const check = runEnvironment(root, "check", fakeTools);

    assert.equal(check.status, 1);
    assert.doesNotMatch(
      await fs.readFile(commandLogPath, "utf8"),
      /^(?:pnpm:install|npm:|corepack:|go:)/mu
    );
    assert.match(check.stdout, /repository setup/u);
    assert.match(check.stdout, /environment\.js setup/u);
    assert.equal(
      run("git", ["config", "--local", "--list"], root).stdout,
      configBefore
    );
    assert.deepEqual(
      await Promise.all(
        repositoryHookNames.map(
          async (hookName) =>
            (await fs.stat(path.join(root, ".githooks", hookName))).mode
        )
      ),
      modesBefore
    );
  } finally {
    await fs.rm(tempRoot, { recursive: true, force: true });
  }
});

test("environment requires exact SCC without installing it", async () => {
  const tempRoot = await fs.mkdtemp(
    path.join(os.tmpdir(), "skills environment metrics ")
  );
  try {
    const root = await createRepository(tempRoot, "metrics repository");
    const commandLogPath = path.join(tempRoot, "missing-tool-calls.log");
    const missingTools = await createFakeToolPath(
      path.join(tempRoot, "missing"),
      { commandLogPath, includeGitVersionProbe: true, scc: "missing" }
    );
    const missing = runEnvironment(
      root,
      "setup",
      missingTools,
      environmentWith(missingTools, "")
    );
    assert.equal(missing.status, 1);
    assert.match(
      missing.stderr,
      /does not install them: scc \(scc was not found on PATH\)/u
    );
    assert.match(
      missing.stderr,
      /Activate SCC 4\.0\.0 on PATH[\s\S]*go install github\.com\/boyter\/scc\/v4@v4\.0\.0/u
    );
    assert.doesNotMatch(
      await fs.readFile(commandLogPath, "utf8"),
      /^(?:pnpm:install|npm:|corepack:|go:)/mu
    );
    assert.equal(
      run("git", ["config", "--local", "--get", "core.hooksPath"], root).status,
      1,
      "missing metric prerequisites must stop setup before repository writes"
    );

    const probeFailureTools = await createFakeToolPath(
      path.join(tempRoot, "probe failure"),
      { scc: "probe-failure" }
    );
    const probeFailure = runEnvironment(root, "check", probeFailureTools);
    assert.equal(probeFailure.status, 1);
    assert.match(probeFailure.stdout, /\[error\]\s+scc/u);
    assert.match(probeFailure.stdout, /scc probe failed/u);
  } finally {
    await fs.rm(tempRoot, { recursive: true, force: true });
  }
});

test("Gate environment check accepts Bun version drift and rejects required tool failures without repository setup", async () => {
  const tempRoot = await fs.mkdtemp(
    path.join(os.tmpdir(), "skills Gate environment ")
  );
  try {
    const root = await createRepository(
      tempRoot,
      "Gate environment repository"
    );
    const commandLogPath = path.join(tempRoot, "gate-tool-calls.log");
    const readyTools = await createFakeToolPath(path.join(tempRoot, "ready"), {
      bunVersion: "1.4.4",
      commandLogPath
    });
    const ready = runEnvironment(root, "gate", readyTools);
    requireSuccess(ready, "Gate environment with a newer Bun");
    assert.match(ready.stdout, /Gate environment is ready/u);
    assert.match(ready.stdout, /\[ok\]\s+bun 1\.4\.4/u);
    assert.match(ready.stdout, /\[ok\]\s+node 24\.18\.0/u);
    assert.match(ready.stdout, /\[ok\]\s+scc 4\.0\.0/u);
    assert.doesNotMatch(ready.stdout, /repository setup|codegraph index/u);

    const driftedTools = await createFakeToolPath(
      path.join(tempRoot, "drifted metric tool"),
      { scc: "mismatch", commandLogPath }
    );
    const drifted = runEnvironment(root, "gate", driftedTools);
    assert.equal(drifted.status, 1);
    assert.match(
      drifted.stdout,
      /Gate environment[\s\S]*\[mismatch\]\s+scc 4\.0\.1 - expected 4\.0\.0/u
    );
    assert.doesNotMatch(drifted.stdout, /repository setup|codegraph index/u);
    assert.doesNotMatch(
      await fs.readFile(commandLogPath, "utf8"),
      /^(?:pnpm:install|npm:|corepack:|go:)/mu
    );
  } finally {
    await fs.rm(tempRoot, { recursive: true, force: true });
  }
});

test("environment reuses available Bun versions without pinning or installing them", async () => {
  const tempRoot = await fs.mkdtemp(
    path.join(os.tmpdir(), "skills environment Bun runtime ")
  );
  try {
    const root = await createRepository(tempRoot, "Bun runtime repository");
    const commandLogPath = path.join(tempRoot, "bun-tool-calls.log");
    const tools = await createFakeToolPath(tempRoot, {
      bunVersion: "1.4.1",
      commandLogPath
    });
    const setup = runEnvironment(root, "setup", tools);
    requireSuccess(setup, "environment setup with Bun 1.4.1");
    assert.match(setup.stdout, /\[ok\]\s+bun 1\.4\.1/u);
    assert.doesNotMatch(
      await fs.readFile(commandLogPath, "utf8"),
      /^(?:npm:|corepack:)/mu
    );
  } finally {
    await fs.rm(tempRoot, { recursive: true, force: true });
  }
});

test("environment requires the Vibe Node runtime minimum", async () => {
  const tempRoot = await fs.mkdtemp(
    path.join(os.tmpdir(), "skills environment Node runtime ")
  );
  try {
    const root = await createRepository(tempRoot, "Node runtime repository");
    const outdatedTools = await createFakeToolPath(tempRoot, {
      nodeVersion: "24.17.0"
    });
    const outdated = runEnvironment(root, "gate", outdatedTools);
    assert.equal(outdated.status, 1);
    assert.match(
      outdated.stdout,
      /\[outdated\]\s+node 24\.17\.0 - requires >= 24\.18\.0/u
    );
  } finally {
    await fs.rm(tempRoot, { recursive: true, force: true });
  }
});
