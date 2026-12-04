"use strict";

const MAX_DIAGNOSTIC_CHARS = 500;

function diagnostic(error, token) {
  const code = error?.code;
  const detail = typeof error === "string" ? error : error?.message;
  return {
    code: typeof code === "string" && /^[A-Za-z0-9_]{1,40}$/.test(code) ? code : undefined,
    message: typeof detail === "string" ? safeMessage(detail, token) : "Unexpected failure"
  };
}

function safeMessage(message, token) {
  // A helper or SDK exception can echo settings or credentials. Suppress settings
  // as a whole, but keep ordinary path and OS diagnostics useful to the operator.
  if (/"(?:token|session)"\s*:/i.test(message)) return "Details omitted because they contain settings or credentials";
  if (token) message = message.replaceAll(token, "[redacted]");
  message = message.replace(/\bBearer\s+\S+/gi, "Bearer [redacted]")
    .replace(/(?<![A-Za-z0-9_-])[A-Za-z0-9_-]{43}(?![A-Za-z0-9_-])/g, "[redacted]")
    .replace(/[\p{Cc}\p{Cf}\p{Cs}\p{Zl}\p{Zp}]/gu, " ").replace(/ +/g, " ").trim();
  return Array.from(message).slice(0, MAX_DIAGNOSTIC_CHARS).join("") || "Unexpected failure";
}

module.exports = { diagnostic };
