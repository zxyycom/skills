"use strict";

// Offline host: only this fixture may simulate the Eagle write inside a TempDir.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const plugin = "../../eagle-fixed-index-service/";
const { start } = require(plugin + "service.cjs");
const { normal } = require(plugin + "protocol.cjs");

assert.equal(
  normal(String.raw`\\?\D:\Library\Asset.library`, path.win32),
  normal(String.raw`d:\library\asset.library`, path.win32)
);
assert.notEqual(
  normal(String.raw`\\?\D:\Library\Asset.library`, path.win32),
  normal(String.raw`d:\library\asset.library-other`, path.win32)
);

async function waitForRelease(root) {
  await fs.writeFile(path.join(root, "target-reading"), "");
  for (;;) {
    const released = await fs.stat(path.join(root, "release-target")).then(
      () => true,
      () => false
    );
    if (released) return;
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
}

function observeReplayVisit(mailbox, root) {
  const open = fs.opendir;
  fs.opendir = async (dir) => {
    const entries = await open(dir);
    if (normal(dir) !== normal(mailbox)) return entries;
    const job = await fs
      .readFile(path.join(root, "observe-replay-job"), "utf8")
      .catch(() => "");
    if (!job) return entries;
    return (async function* () {
      for await (const entry of entries) {
        yield entry;
        // The service awaits each job before requesting the next entry.
        if (entry.name === job)
          await fs.writeFile(path.join(root, "visited-replay-job"), job);
      }
    })();
  };
}

async function run(config, original, mode) {
  const root = path.dirname(config);
  const calls = path.join(root, "sdk-calls");
  const { library, mailbox } = JSON.parse(await fs.readFile(config, "utf8"));
  if (mode === "observe-replay") observeReplayVisit(mailbox, root);
  const eagle = {
    library: { path: mode === "wrong-active" ? root : library },
    item: {
      getById: async (id) => {
        if (mode === "pause-target") await waitForRelease(root);
        const item = {
          id,
          isDeleted: false,
          ext: "json",
          filePath: original,
          tags: []
        };
        if (mode !== "no-sdk") {
          item.replaceFile = async (source) => {
            assert.equal(source.endsWith(path.sep + "fixed-index.json"), true);
            await fs.appendFile(calls, id + "\n");
            await fs.copyFile(source, original);
          };
        }
        return item;
      }
    }
  };
  await start(eagle, config);
  await fs.writeFile(path.join(root, "host-ready"), "");
}

run(...process.argv.slice(2)).catch((error) => {
  console.error(error);
  process.exit(1);
});
