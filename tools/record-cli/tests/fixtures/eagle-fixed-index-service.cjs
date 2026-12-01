"use strict";

// Offline host: only this fixture may simulate the Eagle write inside a TempDir.
const fs = require("node:fs/promises");
const path = require("node:path");
const { start } = require("../../eagle-fixed-index-service/service.cjs");

async function run(config, original) {
  const root = path.dirname(config);
  const calls = path.join(root, "sdk-calls");
  const { library } = JSON.parse(await fs.readFile(config, "utf8"));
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
