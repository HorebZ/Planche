import { cargoRunnerConfig, signingIdentity } from "./macos-signing";

export function devArgs(input: string[], platform: NodeJS.Platform = process.platform) {
  const args = [...input];

  if (platform === "darwin") {
    let separator = args.indexOf("--");

    if (separator === -1) {
      args.push("--");
      separator = args.length - 1;
    }

    args.splice(separator + 1, 0, "--config", cargoRunnerConfig());
  }

  return [process.execPath, "run", "--cwd", "app", "tauri", "dev", ...args];
}

if (import.meta.main) {
  if (process.platform === "darwin") {
    await signingIdentity();
  }

  process.execve(process.execPath, devArgs(process.argv.slice(2)), process.env);
}
