"use strict";
const fs = require("node:fs/promises");
const path = require("node:path");
const net = require("node:net");
const { createController } = require("../../eagle-replace-service/controller.cjs");
const { windowsSettings } = require("../../eagle-replace-service/settings.cjs");

async function freePort() {
  const probe = net.createServer();
  await new Promise((resolve, reject) => {
    probe.once("error", reject);
    probe.listen(0, "127.0.0.1", resolve);
  });
  const { port } = probe.address();
  await new Promise((resolve) => probe.close(resolve));
  return port;
}

function memorySettings(port) {
  let value = { port, session: null };
  return {
    async read() { return structuredClone(value); },
    async write(next) { value = structuredClone(next); }
  };
}

// root must be a caller-owned synthetic fixture folder; production configuration is never consulted.
async function createFixture(root, { realSettings = process.platform === "win32" } = {}) {
  const library = path.join(root, "A.library");
  const other = path.join(root, "B.library");
  const localAppData = path.join(root, "LocalAppData");
  await Promise.all([library, other, localAppData].map((folder) => fs.mkdir(folder)));
  const port = await freePort();
  const settings = realSettings ? windowsSettings(localAppData) : memorySettings(port);
  const settingsPath = path.join(localAppData, "resource-records", "eagle-replace-http", "settings.json");
  const items = new Map();
  const calls = { lookups: [], writes: 0 };
  const events = {};
  const eagle = {
    library: { path: library },
    dialog: {
      async showMessageBox() { return { response: 0 }; }
    },
    onLibraryChanged(cb) { events.switch = cb; },
    onPluginBeforeExit(cb) { events.exit = cb; },
    item: {
      beforeLookup: null,
      replacement: null,
      async getById(id) {
        calls.lookups.push(id);
        await this.beforeLookup?.(id);
        const item = items.get(id);
        if (!item) return null;
        return {
          ...item,
          replaceFile: (source) => {
            calls.writes += 1;
            if (!this.replacement) throw new Error("Fixture has no write behavior");
            return this.replacement(item, source);
          }
        };
      }
    }
  };
  const messages = [];
  const newPanel = () => createController(eagle, {
    settings,
    onChange(state, message) { messages.push({ state, message }); }
  });
  const controller = newPanel();
  await controller.ready;
  if (realSettings) {
    if (controller.state().phase !== "stopped") {
      throw new Error(`Fixture cannot read private Windows settings: ${messages.at(-1)?.message}`);
    }
    await controller.savePort(port);
    if (controller.state().port !== port) {
      throw new Error(`Fixture cannot save its loopback port: ${messages.at(-1)?.message}`);
    }
  }
  return {
    library, other, localAppData, settingsPath, settings, controller, eagle, items, calls, messages, newPanel,
    switchLibrary(target) { eagle.library.path = target; events.switch(target); },
    exit() { events.exit(); },
    async put(id, name, bytes) {
      const filePath = path.join(library, name);
      await fs.writeFile(filePath, bytes);
      items.set(id, { id, isDeleted: false, filePath });
      return filePath;
    }
  };
}

module.exports = { createFixture, freePort };
