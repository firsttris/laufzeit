/**
 * Runs the shared `checks` of firsttris/workflows (its README, "Checks"; settings in checks.json) from
 * a shallow clone in .cache/workflows. Not a dependency in package.json: that would be a package from
 * GitHub, and the Flatpak's offline sources (flatpak/lock-from-bun.py) only know the npm registry.
 * An existing clone is reused; delete .cache/workflows to get the newest v1.
 */
import { existsSync, rmSync } from "node:fs";

const REF = "v1";
const DIR = ".cache/workflows";

const run = (cmd: string[], cwd = ".") => {
  const { exitCode } = Bun.spawnSync(cmd, { cwd, stdio: ["inherit", "inherit", "inherit"] });
  if (exitCode !== 0) process.exit(exitCode ?? 1);
};

// The parser is installed last: without it an earlier run was interrupted
if (!existsSync(`${DIR}/node_modules/oxc-parser`)) {
  rmSync(DIR, { recursive: true, force: true });
  run(["git", "-c", "advice.detachedHead=false", "clone", "--quiet", "--depth", "1", "--branch", REF, "https://github.com/firsttris/workflows", DIR]);
  run(["bun", "install", "--frozen-lockfile", "--production", "--silent"], DIR);
}
run(["bun", `${DIR}/checks/cli.ts`, ...process.argv.slice(2)]);
