import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import {
  commandDiagnostic,
  requireAstGrepExecutable,
  runSnapshotCommand
} from "./snapshot/snapshot-files.ts";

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

export async function provisionFixtureAstGrep(root: string): Promise<void> {
  const installed = await requireAstGrepExecutable(process.cwd());
  if (process.platform === "win32") {
    const cli = path.join(root, "node_modules", "@ast-grep", "cli");
    await fs.mkdir(cli, { recursive: true });
    await fs.copyFile(installed, path.join(cli, "ast-grep.exe"));
  } else {
    const bin = path.join(root, "node_modules", ".bin");
    await fs.mkdir(bin, { recursive: true });
    await fs.writeFile(
      path.join(bin, "ast-grep"),
      `#!/bin/sh\nexec "${installed.replace(/["`$\\]/gu, "\\$&")}" "$@"\n`,
      { mode: 0o755 }
    );
  }
}

export async function withSnapshotFixture<T>(
  scripts: Record<string, string>,
  files: Record<string, string>,
  operation: (root: string) => Promise<T>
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
    const initialized = await runSnapshotCommand(
      "git",
      ["init", "--quiet", "--template="],
      root
    );
    if (initialized.exitCode !== 0)
      throw new Error(
        `Could not initialize snapshot fixture: ${commandDiagnostic(initialized)}`
      );
    await provisionFixtureAstGrep(root);
    return await operation(root);
  });
}
