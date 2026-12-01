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

async function run(config, original, mode) {
  const root = path.dirname(config);
  const calls = path.join(root, "sdk-calls");
  const { library } = JSON.parse(await fs.readFile(config, "utf8"));
  // The receiver clock need not agree exactly with the submitting process.
  const clock = Date.now.bind(Date);
  Date.now = () => clock() - 250;
  const eagle = {
    library: { path: mode === "wrong-active" ? root : library },
    item: {
      getById: async (id) => {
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

run(...process.argv.slice(2)).catch((error) => {
  console.error(error);
  process.exit(1);
});
