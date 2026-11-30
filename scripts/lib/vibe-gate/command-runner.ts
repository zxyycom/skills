import { externalProcessClaim, gateResourceCapacities } from "./contracts.ts";

// 命令的生命周期、输出上限和 transcript 由原生 commandCheck 承接。
export type GateCommand = Readonly<{
  args: readonly string[];
  command: "bun" | "node" | "cargo";
}>;

export const gateCommandPolicy = {
  environment: { mode: "inherit" },
  output: { mode: "transcript" },
  timeoutMs: 120_000,
  outputByteLimit: 16 * 1024 * 1024
} as const;

const exclusiveExternalProcessClaim = {
  "external-process": gateResourceCapacities["external-process"]
} as const;
// Two disk-intensive suites cannot share the pool, but a one-slot check can.
const diskIntensiveCommand = { resourceClaims: { "external-process": 2 } };
const commandExecutionOverrides = new Map<
  string,
  Readonly<{
    resourceClaims: Readonly<Record<string, number>>;
    timeoutMs?: number;
  }>
>([
  [
    "script:test:check",
    {
      resourceClaims: exclusiveExternalProcessClaim,
      timeoutMs: 240_000
    }
  ],
  [
    "test:record-rust:cargo",
    {
      resourceClaims: exclusiveExternalProcessClaim,
      timeoutMs: 360_000
    }
  ],
  ["test:test-evidence:case-runtime", diskIntensiveCommand],
  ["test:test-evidence:project-snapshot", diskIntensiveCommand],
  ["test:test-evidence:project-reference-check", diskIntensiveCommand]
]);

export function gateCommandExecutionPolicy(checkId: string) {
  return {
    ...gateCommandPolicy,
    resourceClaims: externalProcessClaim,
    ...commandExecutionOverrides.get(checkId)
  };
}

function quoteCommandArgument(argument: string): string {
  return /^[A-Za-z0-9_./,:=@+%-]+$/u.test(argument)
    ? argument
    : "'" + argument.replaceAll("'", "'\"'\"'") + "'";
}

export function commandText(command: GateCommand): string {
  return [command.command, ...command.args].map(quoteCommandArgument).join(" ");
}
