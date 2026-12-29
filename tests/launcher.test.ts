import { expect, test } from "bun:test";
import { mkdtemp, cp, mkdir, rm, writeFile, chmod } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

const LAUNCHER_SOURCE = new URL("../bin/proof-integrity.ts", import.meta.url);
const NATIVE_PACKAGE = join(
  "@sebastienelet",
  `proof-integrity-review-${process.platform === "darwin" ? "darwin-arm64" : "linux-x64-gnu"}`,
);

async function withTempRoot(run: (root: string) => Promise<void>): Promise<void> {
  const root = await mkdtemp(join(tmpdir(), "proof-launcher-"));
  try {
    await run(root);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
}

async function copyLauncher(root: string): Promise<string> {
  const launcher = join(root, "bin/proof-integrity.ts");
  await mkdir(join(root, "bin"), { recursive: true });
  await cp(LAUNCHER_SOURCE, launcher);
  return launcher;
}

async function writeStubBinary(packageDir: string, script: string): Promise<string> {
  const binDir = join(packageDir, "bin");
  await mkdir(binDir, { recursive: true });
  const binary = join(binDir, "proof-integrity");
  await writeFile(binary, `#!/usr/bin/env bun\n${script}`);
  await chmod(binary, 0o755);
  return binary;
}

test("reports a missing native optional dependency without downloading or building", async () => {
  await withTempRoot(async (root) => {
    const launcher = await copyLauncher(root);
    const result = Bun.spawnSync([process.execPath, launcher, "--help"]);
    expect(result.exitCode).toBe(2);
    expect(result.stdout.toString()).toBe("");
    expect(result.stderr.toString()).toContain("Missing native package");
    expect(result.stderr.toString()).toContain("optional dependencies");
  });
});

test("forwards arguments, input, output and native exit status", async () => {
  await withTempRoot(async (root) => {
    const launcher = await copyLauncher(root);
    const binary = await writeStubBinary(
      join(root, "node_modules", NATIVE_PACKAGE),
      "console.log(JSON.stringify(process.argv.slice(2)));\nconsole.error(await Bun.stdin.text());\nprocess.exit(7);\n",
    );
    const child = Bun.spawn([process.execPath, launcher, "digest", "--file", "space name"], {
      stdin: new TextEncoder().encode("native input"), stdout: "pipe", stderr: "pipe",
    });
    expect(await child.exited).toBe(7);
    expect(await new Response(child.stdout).text()).toBe('["digest","--file","space name"]\n');
    expect(await new Response(child.stderr).text()).toBe("native input\n");
    await chmod(binary, 0o644);
    const failed = Bun.spawnSync([process.execPath, launcher, "--help"]);
    expect(failed.exitCode).toBe(2);
    expect(failed.stderr.toString()).toContain("Cannot execute native CLI");
  });
});

test("preserves termination by a native signal", async () => {
  await withTempRoot(async (root) => {
    const launcher = await copyLauncher(root);
    await writeStubBinary(
      join(root, "node_modules", NATIVE_PACKAGE),
      'process.kill(process.pid, "SIGTERM");\n',
    );
    const child = Bun.spawn([process.execPath, launcher], { stdout: "pipe", stderr: "pipe" });
    await child.exited;
    expect(child.signalCode).toBe("SIGTERM");
  });
});

test("prefers the nearest local package, then a hoisted sibling, independently of the working directory", async () => {
  await withTempRoot(async (root) => {
    const installed = join(root, "installed/node_modules");
    const launcherRoot = join(installed, "@sebastienelet/proof-integrity-review");
    const launcher = await copyLauncher(launcherRoot);
    const workingDirectory = join(root, "unrelated");
    await mkdir(workingDirectory);
    const localPackage = join(launcherRoot, "node_modules", NATIVE_PACKAGE);
    const hoistedPackage = join(installed, NATIVE_PACKAGE);
    for (const [directory, exitCode] of [
      [localPackage, 11],
      [hoistedPackage, 7],
      [join(installed, "node_modules", NATIVE_PACKAGE), 29],
      [join(workingDirectory, "node_modules", NATIVE_PACKAGE), 23],
    ] as const) {
      await writeStubBinary(directory, `process.exit(${exitCode});\n`);
    }
    const launch = () => Bun.spawnSync([process.execPath, launcher], { cwd: workingDirectory });
    expect(launch().exitCode).toBe(11);
    await rm(localPackage, { recursive: true });
    expect(launch().exitCode).toBe(7);
    await rm(hoistedPackage, { recursive: true });
    const missing = launch();
    expect(missing.exitCode).toBe(2);
    expect(missing.stderr.toString()).toContain("Missing native package");
  });
});
