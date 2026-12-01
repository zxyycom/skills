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

function observeJobVisit(mailbox, root) {
  const open = fs.opendir;
  fs.opendir = async (dir) => {
    const entries = await open(dir);
    if (normal(dir) !== normal(mailbox)) return entries;
    const job = await fs
      .readFile(path.join(root, "observe-job"), "utf8")
      .catch(() => "");
    if (!job) return entries;
    return (async function* () {
      for await (const entry of entries) {
        yield entry;
        // The service awaits each job before requesting the next entry.
        if (entry.name === job)
          await fs.writeFile(path.join(root, "visited-" + job), "");
      }
    })();
  };
}

async function run(config, original, mode) {
  const root = path.dirname(config);
  const calls = path.join(root, "sdk-calls");
  const { library, mailbox, itemId } = JSON.parse(
    await fs.readFile(config, "utf8")
  );
  if (mode === "observe-job") observeJobVisit(mailbox, root);
  let mediaReads = 0;
  const armEdit =
    mode === "edit-during-display"
      ? editDuringBindingCheck(config, library)
      : null;
  const eagle = {
    library: { path: mode === "wrong-active" ? root : library },
    item: {
      getById: async (id) => {
        if (mode === "pause-target") await waitForRelease(root);
        if (id !== itemId) {
          const snapshot = await fixtureCard(library, id, root, mode);
          armEdit?.(id);
          if (++mediaReads === 2) {
            if (mode === "revoke-during-final-read") await fs.unlink(config);
            if (mode === "rebind-during-final-read") {
              const bytes = await fs.readFile(config, "utf8");
              await fs.writeFile(config, bytes.replace('"FIXED"', '"OTHER"'));
            }
          }
          return snapshot;
        }
        const item = {
          id,
          isDeleted: false,
          ext: "json",
          filePath: original,
          tags: []
        };
        if (mode !== "no-sdk") {
          item.replaceFile = async (source) => {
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

// A fresh getById returns a snapshot, not a live object. Edit native storage
// during the last asynchronous binding read, not as a side effect of getById.
function editDuringBindingCheck(config, library) {
  const realpath = fs.realpath;
  let media;
  fs.realpath = async (file, ...options) => {
    if (media && normal(file) === normal(config)) {
      fs.realpath = realpath;
      const cardFile = path.join(library, ".fixture-card-" + media + ".json");
      const card = JSON.parse(await fs.readFile(cardFile, "utf8"));
      card.name = "hand edit";
      await fs.writeFile(cardFile, JSON.stringify(card));
    }
    return realpath(file, ...options);
  };
  return (id) => {
    media = id;
  };
}

async function fixtureCard(library, id, root, mode) {
  assert.match(id, /^[A-Za-z0-9_-]{1,128}$/);
  const file = path.join(library, ".fixture-card-" + id + ".json");
  const item = JSON.parse(await fs.readFile(file, "utf8"));
  const save = async () => {
    // Model SDK persistence; record every changed native data property, so
    // tests detect unauthorized mutations, not just the two intended fields.
    await fs.appendFile(path.join(root, "display-calls"), id + "\n");
    await fs.writeFile(file, JSON.stringify(item));
    if (mode === "lost-display-receipt") throw new Error("after save");
  };
  Object.defineProperty(item, "save", { value: save });
  return item;
}

run(...process.argv.slice(2)).catch((error) => {
  console.error(error);
  process.exit(1);
});
