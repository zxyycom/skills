"use strict";
const { spawn } = require("node:child_process");
const { localPath, pwshPath, psArgs } = require("./paths.cjs");
const { diagnostic } = require("./diagnostic.cjs");

const DEFAULT_PORT = 41597;
const MAX_BYTES = 64 * 1024;
const MAX_DIAGNOSTIC_BYTES = 8 * 1024;
const validPort = (port) => Number.isInteger(port) && port >= 1 && port <= 65535;
const validPortPreference = (value) => value === "auto" || validPort(value);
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
  const problem = settingsProblem(data);
  if (problem) throw new Error(problem);
  return data;
}

function settingsProblem(data) {
  const legacy = fields(data, ["port", "session"]);
  const extended = fields(data, ["port", "session", "portPreference"]);
  if (!legacy && !extended) return "Invalid settings fields";
  if (!validPort(data.port)) return "Invalid settings port";
  const { session, portPreference } = data;
  if (extended && !validPortPreference(portPreference)) return "Invalid settings portPreference";
  if (session !== null && !validSession(session)) return "Invalid session";
}

function validSession(session) {
  if (!fields(session, ["id", "token", "libraryPath", "mode"])) return false;
  return matchesString(session.id, idPattern) && matchesString(session.token, tokenPattern) &&
    !!localPath(session.libraryPath) && ["read", "read-write"].includes(session.mode);
}

function matchesString(value, pattern) {
  return typeof value === "string" && pattern.test(value);
}

function parseHelperDiagnostic(stderr) {
  let detail;
  try { detail = JSON.parse(stderr); } catch { return null; }
  if (fields(detail, ["code", "message"]) && matchesString(detail.code, /^0x[\da-f]{8}$/i) &&
      typeof detail.message === "string") {
    return diagnostic(detail);
  }
  return null;
}

function helperError(action, code, stderr, processError) {
  const prefix = `Windows settings access failed (${action})`;
  const standardError = stderr.toString("utf8");
  const detail = parseHelperDiagnostic(standardError);
  if (detail) {
    const error = new Error(`${prefix}: ${detail.message}`);
    error.code = detail.code;
    return error;
  }
  return new Error(`${prefix}: ${helperStartupError(code, standardError, processError)}`);
}

function helperStartupError(code, stderr, processError) {
  if (processError?.code === "ENOENT") return "PowerShell 7 is missing. Check %ProgramFiles%\\PowerShell\\7\\pwsh.exe.";
  const securityError = /CategoryInfo\s*:\s*SecurityError[\s\S]*FullyQualifiedErrorId\s*:\s*UnauthorizedAccess/;
  if (securityError.test(stderr)) return "PowerShell could not load the helper (UnauthorizedAccess). Check execution policy and script permissions.";
  return processError?.code ?? `PowerShell exit ${code ?? "unknown"}`;
}

function run(action, root, input) {
  return new Promise((resolve, reject) => {
    const child = spawn(pwshPath(), [...psArgs("windows-settings.ps1"), "-Action", action, "-LocalAppData", root], {
      windowsHide: true,
      stdio: ["pipe", "pipe", "pipe"]
    });
    const chunks = [];
    const stderr = [];
    let size = 0;
    let diagnosticSize = 0;
    let limitError;
    const timer = setTimeout(() => {
      limitError = "PowerShell timed out";
      child.kill();
    }, 10000);
    child.stdout.on("data", (chunk) => {
      size += chunk.length;
      if (size <= MAX_BYTES) chunks.push(chunk);
      else {
        limitError = "Settings output exceeds size limit";
        child.kill();
      }
    });
    child.stderr.on("data", (chunk) => {
      diagnosticSize += chunk.length;
      if (diagnosticSize <= MAX_DIAGNOSTIC_BYTES) stderr.push(chunk);
    });
    let processError;
    const fail = (error) => { processError = error; };
    child.stdout.on("error", fail);
    child.stderr.on("error", fail);
    child.stdin.on("error", fail);
    child.on("error", fail);
    child.on("close", (code) => {
      clearTimeout(timer);
      if (limitError) reject(new Error(`Windows settings access failed (${action}): ${limitError}`));
      else if (!processError && code === 0) resolve(Buffer.concat(chunks));
      else reject(helperError(action, code, Buffer.concat(stderr), processError));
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
      return bytes.length ? parse(bytes) : { port: DEFAULT_PORT, session: null, portPreference: "auto" };
    },
    async write(settings) {
      const bytes = Buffer.from(JSON.stringify(settings) + "\n");
      if (bytes.length > MAX_BYTES) throw new Error("Settings too large");
      parse(bytes);
      await run("write", root, bytes);
    }
  };
}

module.exports = { DEFAULT_PORT, validPortPreference, windowsSettings };
