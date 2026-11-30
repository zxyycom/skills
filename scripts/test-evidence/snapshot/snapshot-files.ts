import { spawn } from "node:child_process";
import fs from "node:fs/promises";
import path from "node:path";
import type { CommandResult } from "./snapshot-types.ts";
import { repositoryAstGrepVersion } from "./snapshot-types.ts";

const commandOutputByteLimit = 67_108_864;

export function snapshotFailure(message: string): Error {
  return new Error(`test-evidence snapshot: ${message}`);
}

export function isWithin(root: string, candidate: string): boolean {
  const relative = path.relative(root, candidate);
  return (
    relative === "" ||
    (!relative.startsWith("..") && !path.isAbsolute(relative))
  );
}

export async function requireRegularProjectFile(
  workspaceRoot: string,
  relativePath: string,
  description: string
): Promise<string> {
  if (
    relativePath.length === 0 ||
    path.isAbsolute(relativePath) ||
    relativePath.includes("\0")
  ) {
    throw snapshotFailure(`${description} must be a non-empty relative path`);
  }
  const resolved = path.resolve(workspaceRoot, relativePath);
  if (!isWithin(workspaceRoot, resolved)) {
    throw snapshotFailure(
      `${description} must remain inside the workspace: ${relativePath}`
    );
  }
  let stat: Awaited<ReturnType<typeof fs.lstat>>;
  try {
    stat = await fs.lstat(resolved);
  } catch (error) {
    throw snapshotFailure(
      `${description} is unavailable: ${relativePath} (${error instanceof Error ? error.message : String(error)})`
    );
  }
  if (stat.isSymbolicLink() || !stat.isFile()) {
    throw snapshotFailure(
      `${description} must be a regular file: ${relativePath}`
    );
  }
  return resolved;
}

export function posixRelative(workspaceRoot: string, filePath: string): string {
  const relative = path.relative(workspaceRoot, filePath);
  if (!isWithin(workspaceRoot, filePath) || relative.length === 0) {
    throw snapshotFailure(
      `could not create a project-relative path for ${filePath}`
    );
  }
  return relative.split(path.sep).join("/");
}

export async function runSnapshotCommand(
  executable: string,
  args: readonly string[],
  workspaceRoot: string,
  environment: NodeJS.ProcessEnv = process.env
): Promise<CommandResult> {
  return await new Promise((resolve, reject) => {
    const child = spawn(executable, args, {
      cwd: workspaceRoot,
      env: { ...environment, NO_COLOR: "1" },
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true
    });
    let stdout = "";
    let stderr = "";
    let outputBytes = 0;
    let outputExceededLimit = false;
    const countOutput = (chunk: string): boolean => {
      if (outputExceededLimit) return false;
      outputBytes += Buffer.byteLength(chunk);
      if (outputBytes > commandOutputByteLimit) {
        outputExceededLimit = true;
        child.kill();
        return false;
      }
      return true;
    };
    child.stdout.setEncoding("utf8");
    child.stderr.setEncoding("utf8");
    child.stdout.on("data", (chunk: string) => {
      if (countOutput(chunk)) stdout += chunk;
    });
    child.stderr.on("data", (chunk: string) => {
      if (countOutput(chunk)) stderr += chunk;
    });
    child.once("error", reject);
    child.once("close", (exitCode) => {
      if (outputExceededLimit) {
        reject(
          snapshotFailure("subprocess output exceeded its 64 MiB safety limit")
        );
        return;
      }
      resolve({ exitCode, stdout, stderr });
    });
  });
}

export function commandDiagnostic(result: CommandResult): string {
  return (
    [result.stderr.trim(), result.stdout.trim()].filter(Boolean).join("\n") ||
    `exit ${result.exitCode}`
  );
}

export async function requireAstGrepExecutable(
  workspaceRoot: string
): Promise<string> {
  // ast-grep owns this native Windows binary through its package postinstall.
  // A .cmd shim cannot preserve the multiline --inline-rules argument.
  const executable = path.join(
    workspaceRoot,
    "node_modules",
    ...(process.platform === "win32"
      ? ["@ast-grep", "cli", "ast-grep.exe"]
      : [".bin", "ast-grep"])
  );
  return await requireRegularProjectFile(
    workspaceRoot,
    path.relative(workspaceRoot, executable),
    "project-local ast-grep executable"
  );
}

export async function probeAstGrep(
  workspaceRoot: string,
  runCommand = runSnapshotCommand
): Promise<{ executable: string; version: string }> {
  const executable = await requireAstGrepExecutable(workspaceRoot);
  const result = await runCommand(executable, ["--version"], workspaceRoot);
  const version = result.stdout.trim();
  if (
    result.exitCode !== 0 ||
    version !== `ast-grep ${repositoryAstGrepVersion}`
  ) {
    throw snapshotFailure(
      `project-local ast-grep must be ${repositoryAstGrepVersion}; received ${commandDiagnostic(result)}`
    );
  }
  return { executable, version };
}
