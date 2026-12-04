"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");
const {
  createController
} = require("../../eagle-replace-service/controller.cjs");

function pendingAuthorization() {
  const library = path.resolve("A.library");
  const answer = Promise.withResolvers();
  const dialog = Promise.withResolvers();
  let libraryChanged;
  const eagle = {
    library: { path: library },
    dialog: {
      showMessageBox() {
        dialog.resolve();
        return answer.promise;
      }
    },
    onLibraryChanged(callback) {
      libraryChanged = callback;
    },
    onPluginBeforeExit() {}
  };
  const phases = [];
  const publishedModes = [];
  const controller = createController(eagle, {
    settings: {
      async read() {
        return { port: 41597, portPreference: "auto", session: null };
      },
      async write(next) {
        if (next.session) publishedModes.push(next.session.mode);
      }
    },
    onChange({ phase }) {
      phases.push(phase);
    }
  });
  return {
    controller,
    answer,
    dialog,
    phases,
    publishedModes,
    switchAwayAndBack() {
      for (const target of [path.resolve("B.library"), library]) {
        eagle.library.path = target;
        libraryChanged();
      }
    }
  };
}

async function assertLateApprovalIgnored(t, revoke) {
  const state = pendingAuthorization();
  const { controller, answer, dialog, phases, publishedModes } = state;
  t.after(async () => {
    answer.resolve({ response: 0 });
    await controller.stop();
  });
  await controller.ready;
  const authorizing = controller.start("read-write");
  await Promise.race([
    dialog.promise,
    authorizing.then(() => assert.fail("Authorization did not await the dialog"))
  ]);
  assert.equal(controller.state().phase, "authorizing");
  await revoke(state);
  assert.equal(controller.state().phase, "stopped");

  answer.resolve({ response: 1 });
  await authorizing;
  assert.equal(controller.state().phase, "stopped");
  assert.ok(!phases.includes("starting") && !phases.includes("running"), phases.join(", "));
  assert.deepEqual(publishedModes, []);
}

test(
  "a dialog opened before A to B to A cannot authorize a new write session",
  { timeout: 5000 },
  (t) => assertLateApprovalIgnored(t, ({ switchAwayAndBack }) => switchAwayAndBack())
);

test(
  "cancelling pending write authorization ignores a late approval",
  { timeout: 5000 },
  (t) => assertLateApprovalIgnored(t, ({ controller }) => controller.stop())
);
