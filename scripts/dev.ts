import { DEFAULT_DEV_PORT, DEV_PORT_ENV, findFreePort } from "./free-port";
import { cargoRunnerConfig, signingIdentity } from "./macos-signing";

/** Tauri config merged over `tauri.conf.json`, so the window loads the front on the chosen port. */
export function devUrlConfig(port: number) {
  return JSON.stringify({ build: { devUrl: `http://localhost:${port}` } });
}

export function devArgs(
  input: string[],
  platform: NodeJS.Platform = process.platform,
  port = DEFAULT_DEV_PORT,
) {
  const args = ["--config", devUrlConfig(port), ...input];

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

  // On a device (TAURI_DEV_HOST), Vite also opens its HMR socket on the next port.
  const port = await findFreePort(DEFAULT_DEV_PORT, { width: process.env.TAURI_DEV_HOST ? 2 : 1 });
  console.log(`Planche dev server: http://localhost:${port}`);

  process.execve(process.execPath, devArgs(process.argv.slice(2), process.platform, port), {
    ...process.env,
    [DEV_PORT_ENV]: String(port),
  });
}
