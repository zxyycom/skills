"use strict";

// Offline host: only this fixture may simulate the Eagle write inside a TempDir.
const fs = require("node:fs/promises");
const assert = require("node:assert/strict");
const { watch, appendFileSync } = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { start } = require("../../eagle-fixed-index-service/service.cjs");

async function run(config, original) {
  const root = await fs.realpath(path.dirname(config));
  assert.equal(path.dirname(root), await fs.realpath(os.tmpdir()));
  assert.match(path.basename(root), /^\.tmp[A-Za-z0-9_-]+$/);
  const calls = path.join(root, "sdk-calls");
  assert.equal(await fs.realpath(config), path.join(root, "approved.json"));
  const { library, mailbox } = JSON.parse(await fs.readFile(config, "utf8"));
  assert.equal(await fs.realpath(library), path.join(root, "test.library"));
  assert.equal(await fs.realpath(original), path.join(root, "test.library", "index.json"));
  assert.equal(await fs.realpath(mailbox), path.join(root, "mailbox"));
  // Count distinct public offers, not raw watcher events or SDK invocations.
  const seen = new Set();
  watch(mailbox, (_event, name) => {
    if (name?.endsWith(".request") && !seen.has(name)) {
      seen.add(name);
      appendFileSync(path.join(root, "offers"), name + "\n");
    }
  });
  // The receiver clock need not agree exactly with the submitting process.
  const clock = Date.now.bind(Date);
  Date.now = () => clock() - 250;
  const eagle = {
    library: { path: library },
    item: {
      getById: async (id) => {
        return {
          id,
          isDeleted: false,
          ext: "json",
          filePath: original,
          tags: [],
          async replaceFile(source) {
            await fs.appendFile(calls, id + "\n");
            await fs.copyFile(source, original);
          }
        };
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
