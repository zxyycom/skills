import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { initializeGitFixture } from "../../tools/shared/tests/git-fixture.ts";
import { requireAstGrepExecutable } from "./snapshot/snapshot-files.ts";

export async function withTestCommandFixture<T>(
  scripts: Record<string, string>,
  files: Record<string, string>,
  operation: (root: string) => Promise<T>
): Promise<T> {
  const parent = await fs.mkdtemp(
    path.join(os.tmpdir(), "test-evidence-fixture-")
  );
  const root = path.join(parent, "workspace");
  try {
    await fs.mkdir(root);
    await fs.writeFile(
      path.join(root, "package.json"),
      `${JSON.stringify({ scripts }, null, 2)}\n`,
      "utf8"
    );
    for (const [relativePath, source] of Object.entries(files)) {
      const filePath = path.join(root, relativePath);
      await fs.mkdir(path.dirname(filePath), { recursive: true });
      await fs.writeFile(filePath, source, "utf8");
    }
    return await operation(root);
  } finally {
    await fs.rm(parent, { force: true, recursive: true, maxRetries: 3 });
  }
}

export async function provisionFixtureAstGrep(
  root: string,
  mode: "installed" | "version-only" = "installed"
): Promise<void> {
  const windows = process.platform === "win32";
  const executable = path.join(
    root,
    "node_modules",
    ...(windows ? ["@ast-grep", "cli", "ast-grep.exe"] : [".bin", "ast-grep"])
  );
  const directory = path.dirname(executable);
  if (windows && mode === "installed") {
    // Fixtures only execute the installed tool. A junction also works across volumes.
    const installed = requireAstGrepExecutable(process.cwd());
    await fs.mkdir(path.dirname(directory), { recursive: true });
    await fs.symlink(path.dirname(installed), directory, "junction");
    return;
  }
  await fs.mkdir(directory, { recursive: true });
  if (mode === "version-only") {
    // The source fingerprint uses an injected version probe, but still requires a regular file.
    await fs.writeFile(executable, "fixture version probe\n");
    return;
  }
  const installed = requireAstGrepExecutable(process.cwd());
  await fs.writeFile(
    executable,
    `#!/bin/sh\nexec "${installed.replace(/["`$\\]/gu, "\\$&")}" "$@"\n`,
    { mode: 0o755 }
  );
}

export async function withSnapshotFixture<T>(
  scripts: Record<string, string>,
  files: Record<string, string>,
  operation: (root: string) => Promise<T>,
  astGrep: "installed" | "version-only" = "installed"
): Promise<T> {
  return await withTestCommandFixture(scripts, files, async (root) => {
    await fs.writeFile(
      path.join(root, "pnpm-lock.yaml"),
      "lockfileVersion: '9.0'\n",
      "utf8"
    );
    await fs.writeFile(path.join(root, "pnpm-workspace.yaml"), "{}\n", "utf8");
    await fs.writeFile(path.join(root, "tsconfig.json"), "{}\n", "utf8");
    // Source discovery only needs ls-files on the worktree, not Git history.
    initializeGitFixture(root);
    await provisionFixtureAstGrep(root, astGrep);
    return await operation(root);
  });
}
