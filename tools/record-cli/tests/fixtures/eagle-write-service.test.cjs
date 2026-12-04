"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const { setTimeout: delay } = require("node:timers/promises");
const {
  createController
} = require("../../eagle-replace-service/controller.cjs");
const { post, postRaw } = require("./eagle-loopback-http.cjs");
const { scratch } = require("./eagle-plugin-fixture.cjs");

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

test(
  "submitted replacement protects the target across sessions and reports a later SDK rejection",
  { timeout: 90000 },
  async (t) => {
    const { root, library } = await scratch(t);
    const original = path.join(library, "index.json");
    const source = path.join(root, "candidate.json");
    // An equal digest must not confirm the candidate before its SDK call settles.
    const content = Buffer.from('{"candidate":true}');
    await Promise.all([fs.writeFile(original, content), fs.writeFile(source, content)]);
    const finishSdk = Promise.withResolvers();
    let libraryChanged;
    let session;
    let oldToken;
    const replaceFile = t.mock.fn(async (sourcePath) => {
      await finishSdk.promise;
      assert.deepEqual(await fs.readFile(sourcePath), content);
      throw Object.assign(new Error(`Thumbnail failed\nBearer ${oldToken}`), { code: "SDK_THUMBNAIL" });
    });
    const eagle = {
      library: { path: library },
      item: { getById: (id) => ({ id, filePath: original, replaceFile }) },
      dialog: { async showMessageBox() { return { response: 1 }; } },
      onLibraryChanged(callback) { libraryChanged = callback; },
      onPluginBeforeExit() {}
    };
    const controller = createController(eagle, {
      settings: {
        async read() { return { port: 41597, portPreference: "auto", session: null }; },
        async write(snapshot) { session = snapshot.session; }
      }
    });
    t.after(async () => {
      finishSdk.resolve();
      await controller.stop();
    });
    const target = { libraryPath: library, itemId: "A" };
    const replacement = { ...target, sourcePath: source };
    const request = (route, body) => post(controller.state().port, session.token, route, body);
    await controller.ready;
    await controller.start("read-write");
    assert.equal(controller.state().phase, "running", controller.state().message);
    oldToken = session.token;
    const receipt = await request("/v2/replace", replacement);
    assert.deepEqual(receipt, { code: 202, body: { status: "submitted" } });
    assert.deepEqual(replaceFile.mock.calls.map((call) => call.arguments), [[source]]);

    eagle.library.path = path.join(root, "other.library");
    libraryChanged();
    await controller.stop();
    eagle.library.path = library;
    libraryChanged();
    await controller.start("read-write");
    assert.equal(controller.state().phase, "running", controller.state().message);
    assert.notEqual(session.token, oldToken);
    const competing = await request("/v2/replace", replacement);
    assert.equal(competing.code, 409);
    assert.equal(competing.body.status, "not_invoked");
    assert.equal(competing.body.reason, "busy");
    const busyRead = await request("/v1/original", target);
    assert.equal(busyRead.code, 409);
    assert.equal(busyRead.body.status, "rejected");
    assert.equal(busyRead.body.diagnostic.code, "BUSY");
    assert.equal(replaceFile.mock.callCount(), 1);

    finishSdk.resolve();
    const signal = AbortSignal.timeout(5000);
    while (controller.state().inFlight) await delay(10, undefined, { signal });
    const failure = controller.state().lastReplacementFailure;
    assert.equal(failure.itemId, "A");
    assert.equal(failure.libraryPath, library);
    assert.deepEqual(failure.diagnostic, {
      stage: "replace-sdk", code: "SDK_THUMBNAIL", message: "Thumbnail failed Bearer [redacted]"
    });
    const read = await postRaw(controller.state().port, session.token, "/v1/original", target);
    assert.equal(read.code, 200);
    assert.deepEqual(read.body, content);
  }
);
