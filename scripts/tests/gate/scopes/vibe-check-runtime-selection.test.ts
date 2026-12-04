import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import * as v from "valibot";
import { createGateDefinition } from "../../../lib/vibe-gate.ts";
import {
  discoverSelectedSkillPackages,
  parseSkillUpdaterArguments
} from "../../../lib/generation/runtime/skill-runtime-selection.ts";
import {
  buildSourceRuntimeArtifacts,
  captureSourceRuntimeFacts
} from "../../../lib/generation/runtime/source-runtime.ts";
import { withTemporaryDirectory } from "../vibe-check-test-support.ts";
import {
  createRuntimeSelectionFixture,
  runtimeFixtureCli,
  writeRuntimeFixtureFile
} from "./vibe-check-runtime-selection-test-support.ts";

test("selected Definition passes only required consumer skills to the generation provider command", () => {
  const commandSchema = v.looseObject({
    executable: v.string(),
    arguments: v.array(v.string())
  });
  for (const scenario of [
    {
      scope: "selected",
      selectionScopes: [
        "mcpshell",
        "test-evidence",
        "skill-updater",
        "mcpshell"
      ],
      expected: [
        "ai-ready-docs",
        "mcpshell-workspace-tools",
        "test-evidence-review"
      ]
    },
    {
      scope: "selected",
      selectionScopes: ["generated-artifacts", "mcpshell"],
      expected: []
    },
    { scope: "full", selectionScopes: undefined, expected: [] }
  ] as const) {
    const definition = createGateDefinition([], {
      scope: scenario.scope,
      ...(scenario.selectionScopes === undefined
        ? {}
        : { selectionScopes: scenario.selectionScopes })
    });
    const provider = definition.checks.find(
      ({ checkId }) => checkId === "script:check:skill-updaters"
    );
    assert.ok(provider);
    const command = v.parse(commandSchema, provider.options);
    assert.equal(command.executable, "bun");
    assert.deepEqual(command.arguments, [
      "run",
      "check:skill-updaters",
      ...scenario.expected.flatMap((name) => ["--skill", name])
    ]);
  }
});

test("updater scope arguments preserve full defaults and reject invalid write selections", () => {
  assert.deepEqual(parseSkillUpdaterArguments([]), { mode: "check" });
  assert.deepEqual(parseSkillUpdaterArguments(["--write"]), { mode: "write" });
  assert.deepEqual(
    parseSkillUpdaterArguments([
      "--check",
      "--skill",
      "ai-ready-docs",
      "--skill",
      "file-lifecycle-hygiene",
      "--skill",
      "ai-ready-docs"
    ]),
    { mode: "check", skillNames: ["ai-ready-docs", "file-lifecycle-hygiene"] }
  );
  for (const args of [
    ["--skill", "../ai-ready-docs"],
    ["--skill", "ai-ready-docs", "--write"],
    ["--check", "--write"]
  ])
    assert.throws(() => parseSkillUpdaterArguments(args), args.join(" "));
});

test("selected skill discovery ignores unrelated broken packages but rejects invalid selected identities", async () => {
  await withTemporaryDirectory(
    "runtime-selected-discovery-",
    async (directory) => {
      await writeRuntimeFixtureFile(
        directory,
        "skills/alpha/SKILL.md",
        "# alpha\n"
      );
      await fs.mkdir(path.join(directory, "skills/broken"));
      const selected = await discoverSelectedSkillPackages(
        ["alpha"],
        directory
      );
      assert.deepEqual(selected, [
        { name: "alpha", directory: path.join(directory, "skills/alpha") }
      ]);
      await assert.rejects(
        discoverSelectedSkillPackages(["broken"], directory),
        /broken.*SKILL.md/u
      );
      await fs.symlink(
        path.join(directory, "skills/alpha"),
        path.join(directory, "skills/linked"),
        process.platform === "win32" ? "junction" : "dir"
      );
      await assert.rejects(
        discoverSelectedSkillPackages(["linked"], directory),
        /regular directory/u
      );
      await fs.rename(
        path.join(directory, "skills/alpha/SKILL.md"),
        path.join(directory, "skill-target.md")
      );
      await fs.symlink(
        path.join(directory, "skill-target.md"),
        path.join(directory, "skills/alpha/SKILL.md")
      );
      await assert.rejects(
        discoverSelectedSkillPackages(["alpha"], directory),
        /regular file/u
      );
    }
  );
});

test("selected runtime source acquisition follows shared cycles and rejects missing dependencies", async () => {
  await withTemporaryDirectory(
    "runtime-selected-closure-",
    async (directory) => {
      await writeRuntimeFixtureFile(
        directory,
        "package.json",
        JSON.stringify({ packageManager: "pnpm@11.7.0", devDependencies: {} })
      );
      await writeRuntimeFixtureFile(
        directory,
        "tools/alpha/src/index.ts",
        'export { value } from "../../shared/src/leaf.js";\n'
      );
      await writeRuntimeFixtureFile(
        directory,
        "tools/shared/src/leaf.ts",
        'import "../../alpha/src/index.ts";\nexport const value = 1;\n'
      );
      await writeRuntimeFixtureFile(
        directory,
        "tools/unrelated/src/invalid.ts",
        'import "./bad\\x2dname.ts";\n'
      );
      const facts = await captureSourceRuntimeFacts(directory, [
        "tools/alpha/src/index.ts"
      ]);
      assert.deepEqual(
        [...facts.references.keys()]
          .map((file) => path.relative(directory, file))
          .sort(),
        [
          path.join("tools", "alpha", "src", "index.ts"),
          path.join("tools", "shared", "src", "leaf.ts")
        ]
      );
      await writeRuntimeFixtureFile(
        directory,
        "tools/shared/src/leaf.ts",
        'import "./missing.ts";\n'
      );
      await assert.rejects(
        captureSourceRuntimeFacts(directory, ["tools/alpha/src/index.ts"]),
        /ENOENT.*missing.ts/u
      );
    }
  );
});

test("updater CLI ignores unselected package damage but reports drift from a selected dependency", async () => {
  await withTemporaryDirectory("runtime-selected-cli-", async (directory) => {
    await createRuntimeSelectionFixture(directory);
    await writeRuntimeFixtureFile(
      directory,
      "skills/ai-ready-docs/SKILL.md",
      "# ai-ready-docs\n"
    );
    await writeRuntimeFixtureFile(
      directory,
      "skills/ai-ready-docs/pnpm-lock.yaml",
      'lockfileVersion: "9.0"\nimporters:\n  ".":\n    dependencies:\n      "@types/node":\n        specifier: 26.0.1\n'
    );
    const initialized = runtimeFixtureCli(directory, "sync:skill-updaters");
    assert.equal(initialized.status, 0, initialized.stderr);
    const args = ["--skill", "ai-ready-docs"];
    const selectedArtifact =
      "skills/ai-ready-docs/scripts/runtime/tools/shared/src/value.ts";
    await fs.mkdir(path.join(directory, "skills/broken"));
    const passed = runtimeFixtureCli(directory, "check:skill-updaters", args);
    assert.equal(passed.status, 0, passed.stderr);
    const selectedOutput = path.join(directory, selectedArtifact);
    const generatedBytes = await fs.readFile(selectedOutput);
    await writeRuntimeFixtureFile(
      directory,
      "tools/shared/src/value.ts",
      'export const value = "shared source changed";\n'
    );
    const shared = runtimeFixtureCli(directory, "check:skill-updaters", args);
    assert.equal(shared.status, 1);
    assert.equal(shared.stdout, "");
    assert.ok(shared.stderr.includes(selectedArtifact));
    assert.deepEqual(await fs.readFile(selectedOutput), generatedBytes);
  });
});

test("updater CLI rejects an incomplete selection before loading the first adapter", async () => {
  await withTemporaryDirectory(
    "runtime-selected-rejected-cli-",
    async (directory) => {
      await createRuntimeSelectionFixture(directory);
      await writeRuntimeFixtureFile(
        directory,
        "skills/skill-maintainer/SKILL.md",
        "# skill-maintainer\n"
      );
      await writeRuntimeFixtureFile(
        directory,
        "scripts/build/skill-validator.ts",
        'import { writeFileSync } from "node:fs";\nwriteFileSync(new URL("../../adapter-loaded", import.meta.url), "loaded");\nexport function syncRuntime() { return false; }\n'
      );
      const selection = ["--skill", "skill-maintainer"];
      const rejected = runtimeFixtureCli(directory, "check:skill-updaters", [
        ...selection,
        "--skill",
        "missing"
      ]);
      assert.equal(rejected.status, 1, rejected.stderr);
      assert.equal(rejected.stdout, "");
      assert.match(
        rejected.stderr,
        /Unknown or invalid selected skill "missing"/u
      );
      const marker = path.join(directory, "adapter-loaded");
      await assert.rejects(fs.access(marker), { code: "ENOENT" });
      const accepted = runtimeFixtureCli(
        directory,
        "check:skill-updaters",
        selection
      );
      assert.equal(accepted.status, 0, accepted.stderr);
      assert.equal(await fs.readFile(marker, "utf8"), "loaded");
    }
  );
});

test("runtime source boundaries reject parent symlink escapes during capture and build", async () => {
  await withTemporaryDirectory("runtime-parent-escape-", async (directory) => {
    const outside = path.join(directory, "outside");
    const sentinel = 'export const value = "outside sentinel";\n';
    await writeRuntimeFixtureFile(outside, "value.ts", sentinel);

    const workspaceRoot = path.join(directory, "workspace");
    const sourcePath = "tools/alpha/src/index.ts";
    await writeRuntimeFixtureFile(
      workspaceRoot,
      "package.json",
      JSON.stringify({ packageManager: "pnpm@11.7.0", devDependencies: {} })
    );
    await writeRuntimeFixtureFile(
      workspaceRoot,
      sourcePath,
      'export { value } from "../../linked/value.ts";\n'
    );
    await writeRuntimeFixtureFile(
      workspaceRoot,
      "tools/linked/value.ts",
      "export const value = 1;\n"
    );
    const facts = await captureSourceRuntimeFacts(workspaceRoot, [sourcePath]);

    const linked = path.join(workspaceRoot, "tools", "linked");
    await fs.rename(
      linked,
      path.join(workspaceRoot, "tools", "previous-linked")
    );
    await fs.symlink(
      outside,
      linked,
      process.platform === "win32" ? "junction" : "dir"
    );
    const escaped = /Runtime source escapes trusted tools/u;
    await assert.rejects(
      captureSourceRuntimeFacts(workspaceRoot, [sourcePath]),
      escaped
    );
    await assert.rejects(
      buildSourceRuntimeArtifacts(
        {
          workspaceRoot,
          skillName: "alpha",
          nodeEngine: ">=24.18",
          rebuildCommand: "fixture-only",
          entries: [{ sourcePath, outputName: "cli.ts", body: "export {};" }]
        },
        facts
      ),
      escaped
    );
    await assert.rejects(fs.access(path.join(workspaceRoot, "skills")), {
      code: "ENOENT"
    });
    assert.equal(
      await fs.readFile(path.join(outside, "value.ts"), "utf8"),
      sentinel
    );
  });
});
