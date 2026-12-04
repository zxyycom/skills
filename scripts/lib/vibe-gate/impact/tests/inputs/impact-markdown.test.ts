import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { runGit } from "../../../../../tests/gate/vibe-check-test-support.ts";
import {
  prepareFixtureActivation,
  publishFixtureReceipts,
  publishInitialFixtureReceipts,
  withImpactFixture,
  writeImpactFixture
} from "../impact-test-support.ts";

const markdownIgnoreRules = ".log/\nignored-root.markdown\nignored-extra/\n";

test("incremental Markdown proof routes content independently of business TypeScript", async () => {
  await withImpactFixture(async (fixture) => {
    await publishInitialFixtureReceipts(fixture);
    const warm = await prepareFixtureActivation(fixture);
    assert.equal(
      warm.decisions.find(({ checkId }) => checkId === "markdown-lint")?.action,
      "reuse"
    );
    await writeImpactFixture(
      fixture.directory,
      "tools/change-plan/src/value.ts",
      "export const value = 2;\n"
    );
    const code = await prepareFixtureActivation(fixture);
    assert.equal(
      code.decisions.find(({ checkId }) => checkId === "markdown-lint")?.action,
      "reuse"
    );
    await writeImpactFixture(
      fixture.directory,
      "docs/README.md",
      "# Changed\n"
    );
    const markdown = await prepareFixtureActivation(fixture);
    assert.ok(markdown.activeToolIds.includes("markdown-content"));
    assert.ok(markdown.activeCheckIds.includes("markdown-lint"));
  });
});

test("incremental Markdown proof observes ignored source addition, edit, and removal from its selection", async () => {
  await withImpactFixture(async (fixture) => {
    await writeImpactFixture(
      fixture.directory,
      ".gitignore",
      markdownIgnoreRules
    );
    await publishInitialFixtureReceipts(fixture);
    const source = "ignored-extra/nested/note.mArKdOwN";
    const extraRoot = "root-note.MD";
    await writeImpactFixture(fixture.directory, extraRoot, "# Root\n");
    await writeImpactFixture(fixture.directory, source, "# Added\n");
    const added = await prepareFixtureActivation(fixture);
    assert.equal(added.kind, "incremental");
    assert.deepEqual(added.snapshot.unclassifiedPaths, []);
    for (const input of [extraRoot, source]) {
      assert.ok(added.snapshot.files.some(({ path }) => path === input));
    }
    assert.ok(added.activeCheckIds.includes("markdown-lint"));
    assert.equal(
      (await publishFixtureReceipts(fixture, added)).published,
      true
    );
    const warm = await prepareFixtureActivation(fixture);
    assert.equal(
      warm.decisions.find(({ checkId }) => checkId === "markdown-lint")?.action,
      "reuse"
    );

    await writeImpactFixture(fixture.directory, source, "# Edit!\n");
    const edited = await prepareFixtureActivation(fixture);
    assert.ok(edited.activeCheckIds.includes("markdown-lint"));
    assert.equal(
      (await publishFixtureReceipts(fixture, edited)).published,
      true
    );

    await fs.rename(
      path.join(fixture.directory, source),
      path.join(fixture.directory, "ignored-extra/nested/note.txt")
    );
    const removed = await prepareFixtureActivation(fixture);
    assert.equal(removed.kind, "incremental");
    assert.equal(
      removed.snapshot.files.some(({ path }) => path === source),
      false
    );
    assert.ok(removed.activeCheckIds.includes("markdown-lint"));
    assert.equal(
      (await publishFixtureReceipts(fixture, removed)).published,
      true
    );
  });
});

test("incremental Markdown proof applies native exclusions without pruning common configuration", async () => {
  await withImpactFixture(async (fixture) => {
    const excluded = "docs/investigations/_resources/report.md";
    const configuration = "scripts/lib/vibe-gate/checks/native.ts";
    await writeImpactFixture(fixture.directory, excluded, "# Original\n");
    await writeImpactFixture(fixture.directory, configuration, "export {};\n");
    await publishInitialFixtureReceipts(fixture);
    await writeImpactFixture(fixture.directory, excluded, "[broken]()\n");
    assert.equal(
      (await prepareFixtureActivation(fixture)).decisions.find(
        ({ checkId }) => checkId === "markdown-lint"
      )?.action,
      "reuse"
    );
    await writeImpactFixture(
      fixture.directory,
      configuration,
      "export const policy = 'changed';\n"
    );
    const changed = await prepareFixtureActivation(fixture);
    assert.ok(changed.activeCheckIds.includes("markdown-lint"));
  });
});

test("incremental Markdown proof keeps deleted tracked extra documents owned but not selected", async () => {
  await withImpactFixture(async (fixture) => {
    const source = "extra/tracked.markdown";
    await writeImpactFixture(fixture.directory, source, "# Original\n");
    runGit(fixture.directory, ["add", source]);
    await publishInitialFixtureReceipts(fixture);
    await fs.rm(path.join(fixture.directory, source));
    const deleted = await prepareFixtureActivation(fixture);
    assert.equal(deleted.kind, "incremental");
    assert.deepEqual(deleted.snapshot.unclassifiedPaths, []);
    assert.equal(
      deleted.snapshot.files.find(({ path }) => path === source)?.kind,
      "missing"
    );
    assert.ok(deleted.activeCheckIds.includes("markdown-lint"));
    assert.equal(
      (await publishFixtureReceipts(fixture, deleted)).published,
      true
    );
    assert.equal(
      (await prepareFixtureActivation(fixture)).decisions.find(
        ({ checkId }) => checkId === "markdown-lint"
      )?.action,
      "reuse"
    );
  });
});

test("incremental Markdown proof does not claim excluded missing paths as source owners", async () => {
  await withImpactFixture(async (fixture) => {
    const excluded = "build/excluded.md";
    await writeImpactFixture(fixture.directory, excluded, "# Excluded\n");
    runGit(fixture.directory, ["add", excluded]);
    await fs.rm(path.join(fixture.directory, excluded));
    const unknown = await prepareFixtureActivation(fixture);
    assert.equal(unknown.kind, "incremental");
    assert.ok(unknown.snapshot.unclassifiedPaths.includes(excluded));
  });
});

test(
  "incremental Markdown proof invalidates source permission modes",
  { skip: process.platform === "win32" },
  async () => {
    await withImpactFixture(async (fixture) => {
      const source = "ignored-root.markdown";
      await writeImpactFixture(
        fixture.directory,
        ".gitignore",
        markdownIgnoreRules
      );
      await writeImpactFixture(fixture.directory, source, "# Original\n");
      const absolute = path.join(fixture.directory, source);
      await fs.chmod(absolute, 0o600);
      await publishFixtureReceipts(
        fixture,
        await prepareFixtureActivation(fixture)
      );
      await fs.chmod(absolute, 0o644);
      assert.ok(
        (await prepareFixtureActivation(fixture)).activeCheckIds.includes(
          "markdown-lint"
        )
      );
    });
  }
);

test("incremental Markdown proof invalidates a source replaced by a directory", async () => {
  await withImpactFixture(async (fixture) => {
    const source = "ignored-root.markdown";
    await writeImpactFixture(
      fixture.directory,
      ".gitignore",
      markdownIgnoreRules
    );
    await writeImpactFixture(fixture.directory, source, "# Original\n");
    await publishFixtureReceipts(
      fixture,
      await prepareFixtureActivation(fixture)
    );
    const absolute = path.join(fixture.directory, source);
    await fs.rm(absolute);
    await fs.mkdir(absolute);
    assert.ok(
      (await prepareFixtureActivation(fixture)).activeCheckIds.includes(
        "markdown-lint"
      )
    );
  });
});

test(
  "incremental Markdown proof falls back on unreadable extra source collection",
  { skip: process.platform === "win32" || process.getuid?.() === 0 },
  async () => {
    await withImpactFixture(async (fixture) => {
      await writeImpactFixture(
        fixture.directory,
        "extra/private/source.md",
        "# Private\n"
      );
      const directory = path.join(fixture.directory, "extra/private");
      await fs.chmod(directory, 0);
      try {
        const unavailable = await prepareFixtureActivation(fixture);
        assert.equal(unavailable.kind, "fallback");
        assert.match(unavailable.fallbackDetail, /extra[\\/]private/u);
        assert.ok(unavailable.activeCheckIds.includes("markdown-lint"));
      } finally {
        await fs.chmod(directory, 0o700);
      }
    });
  }
);

test(
  "incremental Markdown proof falls back on unreadable ignored source bytes",
  { skip: process.platform === "win32" || process.getuid?.() === 0 },
  async () => {
    await withImpactFixture(async (fixture) => {
      await writeImpactFixture(
        fixture.directory,
        ".gitignore",
        markdownIgnoreRules
      );
      const source = "ignored-extra/private.md";
      await writeImpactFixture(fixture.directory, source, "# Private\n");
      const absolute = path.join(fixture.directory, source);
      await fs.chmod(absolute, 0);
      try {
        const unavailable = await prepareFixtureActivation(fixture);
        assert.equal(unavailable.kind, "fallback");
        assert.match(
          unavailable.fallbackDetail,
          /ignored-extra[\\/]private.md/u
        );
        assert.ok(unavailable.activeCheckIds.includes("markdown-lint"));
      } finally {
        await fs.chmod(absolute, 0o600);
      }
    });
  }
);
