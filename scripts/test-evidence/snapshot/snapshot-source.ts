import { createHash } from "node:crypto";
import { lstatSync, readFileSync } from "node:fs";
import fs from "node:fs/promises";
import path from "node:path";
import * as v from "valibot";
import type { RepositoryTestSource } from "./snapshot-types.ts";
import {
  commandDiagnostic,
  isWithin,
  posixRelative,
  probeAstGrep,
  requireRegularProjectFile,
  runSnapshotCommand,
  snapshotFailure
} from "./snapshot-files.ts";
import {
  repositoryTestProjectId,
  repositoryTestScopeId
} from "./snapshot-types.ts";

export async function snapshotGitEnvironment(
  workspaceRoot: string
): Promise<NodeJS.ProcessEnv> {
  const environment: NodeJS.ProcessEnv = {
    ...Object.fromEntries(
      Object.entries(process.env).filter(([name]) => !/^GIT_TRACE/iu.test(name))
    ),
    // Explicitly disable Trace2 targets inherited from system/global config.
    GIT_TRACE2: "0",
    GIT_TRACE2_EVENT: "0",
    GIT_TRACE2_PERF: "0"
  };
  // Like the repository hooks, let Git name the local overrides that must
  // not follow a subprocess into the explicitly selected worktree.
  const local = await runSnapshotCommand(
    "git",
    ["rev-parse", "--local-env-vars"],
    workspaceRoot,
    environment
  );
  if (local.exitCode !== 0 || local.stdout.trim() === "")
    throw snapshotFailure(
      `could not discover Git local environment keys: ${commandDiagnostic(local)}`
    );
  const localNames = new Set(local.stdout.trim().split(/\r?\n/u));
  for (const name of Object.keys(environment)) {
    if (localNames.has(name.toUpperCase())) delete environment[name];
  }
  return environment;
}

async function listGitSourceFiles(
  workspaceRoot: string,
  args: readonly string[],
  environment: NodeJS.ProcessEnv,
  runCommand: typeof runSnapshotCommand
): Promise<readonly string[]> {
  const result = await runCommand(
    "git",
    [
      // Git for Windows may traverse excluded Cargo build directories before
      // applying pathspecs. Long-path support is local to this invocation.
      ...(process.platform === "win32" ? ["-c", "core.longpaths=true"] : []),
      "ls-files",
      "-z",
      "--exclude-standard",
      ...args
    ],
    workspaceRoot,
    environment
  );
  if (result.exitCode !== 0 || result.stderr.trim().length > 0) {
    throw snapshotFailure(
      `git ls-files failed while fingerprinting source inputs: ${result.stderr.trim() || commandDiagnostic(result)}`
    );
  }
  return result.stdout.split("\0").filter(Boolean);
}

const cargoOutputDirectories = [
  "tools/record-cli/target",
  "tools/record-cli/delivery"
];

async function ignoredCargoSourceFiles(
  workspaceRoot: string,
  environment: NodeJS.ProcessEnv,
  runCommand: typeof runSnapshotCommand
): Promise<readonly string[]> {
  const scope = [
    "--",
    "tools/record-cli",
    ...cargoOutputDirectories.map((directory) => `:(exclude)${directory}`)
  ];
  const candidates = await listGitSourceFiles(
    workspaceRoot,
    ["--others", "--ignored", "--directory", ...scope],
    environment,
    runCommand
  );
  // An ignored subtree may be reported as a single slash-terminated path.
  // Only the two wholly excluded output trees can be dropped at that granularity.
  if (
    candidates.every((candidate) =>
      cargoOutputDirectories.some((directory) => candidate === `${directory}/`)
    )
  )
    return [];
  return await listGitSourceFiles(
    workspaceRoot,
    ["--others", "--ignored", ...scope],
    environment,
    runCommand
  );
}

async function repositorySourceFiles(
  workspaceRoot: string,
  excludedSourcePaths: ReadonlySet<string>,
  runCommand: typeof runSnapshotCommand
): Promise<readonly string[]> {
  const environment = await snapshotGitEnvironment(workspaceRoot);
  const [visible, ignoredCargo] = await Promise.all([
    listGitSourceFiles(
      workspaceRoot,
      ["--cached", "--others", "--", "scripts", "tools", "skills", ".cargo"],
      environment,
      runCommand
    ),
    // Cargo can use source ignored by Git. Build output and delivery tooling
    // are not part of this extra Cargo-only source projection.
    ignoredCargoSourceFiles(workspaceRoot, environment, runCommand)
  ]);
  return [
    ...visible.filter(
      (entry) =>
        entry.startsWith("tools/record-cli/") ||
        /\.(?:[cm]?[jt]s|[jt]sx|json|rs|toml|lock)$/u.test(entry)
    ),
    ...ignoredCargo
  ].filter((entry) => !excludedSourcePaths.has(entry.replaceAll("\\", "/")));
}

function outputSourcePath(
  workspaceRoot: string,
  outputPath: string | undefined
): string | null {
  if (outputPath === undefined) return null;
  const resolved = path.resolve(workspaceRoot, outputPath);
  return isWithin(workspaceRoot, resolved)
    ? posixRelative(workspaceRoot, resolved)
    : null;
}

function digestSourceFile(
  digest: ReturnType<typeof createHash>,
  workspaceRoot: string,
  relativePath: string,
  fixedInputs: ReadonlySet<string>
): void {
  digest.update(relativePath.replaceAll("\\", "/"));
  digest.update("\0");
  try {
    const filePath = requireRegularProjectFile(
      workspaceRoot,
      relativePath,
      "source fingerprint input"
    );
    digest.update(readFileSync(filePath));
  } catch (error) {
    if (fixedInputs.has(relativePath)) throw error;
    const candidate = path.resolve(workspaceRoot, relativePath);
    try {
      lstatSync(candidate);
    } catch (statError) {
      if (
        !(statError instanceof Error) ||
        !("code" in statError) ||
        (statError.code !== "ENOENT" && statError.code !== "ENOTDIR")
      ) {
        throw error;
      }
      digest.update("<missing-from-worktree>");
      digest.update("\0");
      return;
    }
    throw error;
  }
  digest.update("\0");
}

async function requiredToolVersion(
  command: string,
  args: readonly string[],
  cwd: string,
  runCommand: typeof runSnapshotCommand
): Promise<string> {
  const result = await runCommand(command, args, cwd);
  if (result.exitCode !== 0) {
    throw snapshotFailure(
      `could not fingerprint ${command} version: ${commandDiagnostic(result)}`
    );
  }
  const version = result.stdout.trim();
  if (version === "")
    throw snapshotFailure(
      `could not fingerprint ${command} version: empty stdout`
    );
  return version;
}

export async function sourceFingerprint(
  workspaceRoot: string,
  excludedSourcePaths: ReadonlySet<string> = new Set(),
  runCommand = runSnapshotCommand
): Promise<RepositoryTestSource> {
  const fixedInputs = new Set([
    "package.json",
    "pnpm-lock.yaml",
    "pnpm-workspace.yaml",
    "tsconfig.json"
  ]);
  const sources = [
    ...new Set([
      ...fixedInputs,
      ...(await repositorySourceFiles(
        workspaceRoot,
        excludedSourcePaths,
        runCommand
      ))
    ])
  ].sort();
  const digest = createHash("sha256");
  // Hash the sorted inputs serially without dispatching a promise per file.
  for (const relativePath of sources) {
    digestSourceFile(digest, workspaceRoot, relativePath, fixedInputs);
  }
  const [{ version: astVersion }, bunVersion, nodeVersion] = await Promise.all([
    probeAstGrep(workspaceRoot, runCommand),
    requiredToolVersion("bun", ["--version"], workspaceRoot, runCommand),
    requiredToolVersion("node", ["--version"], workspaceRoot, runCommand)
  ]);
  const manifest = v.parse(
    v.object({ scripts: v.optional(v.record(v.string(), v.unknown())) }),
    JSON.parse(
      await fs.readFile(path.join(workspaceRoot, "package.json"), "utf8")
    )
  );
  const cargoEnabled = manifest.scripts?.["test:record-rust"] !== undefined;
  let cargoVersion = "";
  let rustVersion = "";
  if (cargoEnabled) {
    const cargoRoot = path.join(workspaceRoot, "tools/record-cli");
    [cargoVersion, rustVersion] = await Promise.all([
      requiredToolVersion(
        "cargo",
        ["+1.98.1", "--version"],
        cargoRoot,
        runCommand
      ),
      requiredToolVersion("rustc", ["+1.98.1", "-Vv"], cargoRoot, runCommand)
    ]);
  }
  digest.update(
    JSON.stringify({
      cargo: cargoVersion,
      rust: rustVersion,
      rustEnvironment: cargoEnabled
        ? Object.fromEntries(
            [
              "RUSTFLAGS",
              "CARGO_ENCODED_RUSTFLAGS",
              "CARGO_BUILD_TARGET",
              "RUSTC_WRAPPER",
              "RUSTC_WORKSPACE_WRAPPER"
            ].map((key) => [key, process.env[key] ?? null])
          )
        : null,
      arch: process.arch,
      astGrep: astVersion,
      bun: bunVersion,
      node: nodeVersion,
      platform: process.platform
    })
  );
  return {
    projectId: repositoryTestProjectId,
    revision: digest.digest("hex"),
    scopeId: repositoryTestScopeId
  };
}

export async function repositoryTestEvidenceSource(
  workspaceRoot: string,
  options: Readonly<{ outputPath?: string }> = {}
): Promise<RepositoryTestSource> {
  const root = path.resolve(workspaceRoot);
  const output = outputSourcePath(root, options.outputPath);
  return await sourceFingerprint(
    root,
    output === null ? new Set<string>() : new Set<string>([output])
  );
}

export function excludedSnapshotOutput(
  workspaceRoot: string,
  outputPath: string | undefined
): ReadonlySet<string> {
  const output = outputSourcePath(workspaceRoot, outputPath);
  return output === null ? new Set<string>() : new Set<string>([output]);
}
