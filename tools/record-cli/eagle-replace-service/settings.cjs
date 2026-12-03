"use strict";
const { spawn } = require("node:child_process");
const { localPath, powershell, psArgs } = require("./paths.cjs");

const DEFAULT_PORT = 41597;
const MAX_BYTES = 64 * 1024;
const validPort = (port) => Number.isInteger(port) && port >= 1 && port <= 65535;
const tokenPattern = /^[A-Za-z0-9_-]{42}[AEIMQUYcgkosw048]$/;
const idPattern = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

function fields(value, expected) {
  return !!value && typeof value === "object" && !Array.isArray(value) &&
    Object.keys(value).length === expected.length && expected.every((name) => Object.hasOwn(value, name));
}

function parse(bytes) {
  let data;
  try {
    data = JSON.parse(new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes));
  } catch {
    // JSON.parse errors can include part of the settings document.
    throw new Error("Invalid settings JSON");
  }
  if (!fields(data, ["port", "session"]) || !validPort(data.port)) throw new Error("Invalid settings");
  if (data.session !== null && !validSession(data.session)) throw new Error("Invalid session");
  return data;
}

function validSession(session) {
  if (!fields(session, ["id", "token", "libraryPath", "mode"])) return false;
  return matchesString(session.id, idPattern) && matchesString(session.token, tokenPattern) &&
    !!localPath(session.libraryPath) && ["read", "read-write"].includes(session.mode);
}

function matchesString(value, pattern) {
  return typeof value === "string" && pattern.test(value);
}

function run(action, root, input) {
  return new Promise((resolve, reject) => {
    const child = spawn(powershell, [...psArgs("windows-settings.ps1"), "-Action", action, "-LocalAppData", root], {
      windowsHide: true,
      stdio: ["pipe", "pipe", "ignore"]
    });
    const chunks = [];
    let size = 0;
    const timer = setTimeout(() => child.kill(), 10000);
    child.stdout.on("data", (chunk) => {
      size += chunk.length;
      if (size > MAX_BYTES) child.kill();
      else chunks.push(chunk);
    });
    // Failure details may include local paths; callers only receive a safe error category.
    let failed = false;
    const fail = () => { failed = true; };
    child.stdout.on("error", fail);
    child.stdin.on("error", fail);
    child.on("error", fail);
    child.on("close", (code) => {
      clearTimeout(timer);
      if (!failed && code === 0 && size <= MAX_BYTES) resolve(Buffer.concat(chunks));
      else reject(new Error("Windows settings access failed"));
    });
    child.stdin.end(input);
  });
}

function windowsSettings(localAppData = process.env.LOCALAPPDATA) {
  const root = localPath(localAppData);
  if (process.platform !== "win32" || !root) throw new Error("Windows settings path unavailable");
  return {
    async read() {
      const bytes = await run("read", root);
      return bytes.length ? parse(bytes) : { port: DEFAULT_PORT, session: null };
    },
    async write(settings) {
      const bytes = Buffer.from(JSON.stringify(settings) + "\n");
      if (bytes.length > MAX_BYTES) throw new Error("Settings too large");
      parse(bytes);
      await run("write", root, bytes);
    }
  };
}

module.exports = { DEFAULT_PORT, validPort, windowsSettings };
