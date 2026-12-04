import { spawnSync } from "node:child_process";
import fs from "node:fs/promises";
import path from "node:path";
import * as v from "valibot";
import { repositoryRoot } from "../vibe-check-test-support.ts";

const runtimeScriptsSchema = v.object({
  scripts: v.object({
    "check:skill-updaters": v.string(),
    "sync:skill-updaters": v.string()
  })
});
type RuntimeScript = keyof v.InferOutput<
  typeof runtimeScriptsSchema
>["scripts"];

export async function writeRuntimeFixtureFile(
  directory: string,
  relative: string,
  content: string
): Promise<void> {
  const file = path.join(directory, relative);
  await fs.mkdir(path.dirname(file), { recursive: true });
  await fs.writeFile(file, content);
}

export async function createRuntimeSelectionFixture(
  directory: string
): Promise<void> {
  // The CLI resolves its workspace from its module URL, not cwd.
  // Stage its execution modules so the real entry point only sees fixture data.
  const modules = [
    "scripts/build/skill-updaters.ts",
    "scripts/lib/generation/runtime/skill-runtime.ts",
    "scripts/lib/generation/runtime/skill-runtime-selection.ts",
    "scripts/lib/generation/runtime/source-runtime.ts",
    "scripts/lib/generation/runtime/source-runtime-facts.ts",
    "scripts/lib/generation/runtime/source-runtime-sync.ts",
    "scripts/lib/generation/generated-file.ts",
    "scripts/lib/generation/generated-file-header.ts",
    "scripts/lib/generation/generated-typescript-declarations.ts",
    "scripts/lib/generation/generated-declaration-cleanup.ts",
    "scripts/lib/generation/source-map.ts",
    "scripts/lib/project.ts",
    "tools/shared/src/node/main-module.ts",
    "tools/shared/src/node/filesystem.ts",
    "tools/skill-package/src/release-manifest.ts"
  ];
  for (const file of modules)
    await writeRuntimeFixtureFile(
      directory,
      file,
      await fs.readFile(path.join(repositoryRoot, file), "utf8")
    );
  await fs.symlink(
    path.join(repositoryRoot, "node_modules"),
    path.join(directory, "node_modules"),
    process.platform === "win32" ? "junction" : "dir"
  );
  const { scripts } = v.parse(
    runtimeScriptsSchema,
    JSON.parse(
      await fs.readFile(path.join(repositoryRoot, "package.json"), "utf8")
    ) as unknown
  );
  await writeRuntimeFixtureFile(
    directory,
    "package.json",
    JSON.stringify({
      type: "module",
      packageManager: "pnpm@11.7.0",
      scripts,
      devDependencies: { "@types/node": "26.0.1" }
    })
  );
  await writeRuntimeFixtureFile(
    directory,
    "tools/skill-updater/src/index.ts",
    [
      'import path from "node:path";',
      'import { value } from "../../shared/src/value.ts";',
      'export type { UpdaterConfig } from "./types.ts";',
      "export function runSkillUpdaterCli() { return path.basename(value); }",
      ""
    ].join("\n")
  );
  await writeRuntimeFixtureFile(
    directory,
    "tools/skill-updater/src/types.ts",
    "export type UpdaterConfig = Readonly<Record<string, string>>;\n"
  );
  await writeRuntimeFixtureFile(
    directory,
    "tools/shared/src/value.ts",
    'export const value = "healthy";\n'
  );
}

export function runtimeFixtureCli(
  directory: string,
  script: RuntimeScript,
  args: readonly string[] = []
) {
  return spawnSync("bun", ["run", script, ...args], {
    cwd: directory,
    encoding: "utf8",
    timeout: 30_000,
    windowsHide: true
  });
}
