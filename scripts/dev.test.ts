import { expect, test } from "bun:test";
import { devArgs, devUrlConfig } from "./dev";
import { cargoRunnerConfig } from "./macos-signing";

test("macOS inserts the signed runner among Cargo arguments", () => {
  const input = ["--no-watch", "--", "--features", "example"];

  expect(devArgs(input, "darwin").slice(8)).toEqual([
    "--no-watch",
    "--",
    "--config",
    cargoRunnerConfig(),
    "--features",
    "example",
  ]);
  expect(devArgs([], "darwin").slice(8)).toEqual(["--", "--config", cargoRunnerConfig()]);
  expect(input).toEqual(["--no-watch", "--", "--features", "example"]);
});

test("Linux forwards arguments without installing a signing runner", () => {
  const input = ["--no-watch", "--", "--features", "example"];

  expect(devArgs(input, "linux").slice(8)).toEqual(input);
  expect(devArgs([], "linux").slice(8)).toEqual([]);
});

test("given 1420 free, the Tauri window loads the front from 1420", () => {
  expect(devArgs([], "linux").slice(1)).toEqual([
    "run",
    "--cwd",
    "app",
    "tauri",
    "dev",
    "--config",
    devUrlConfig(1420),
  ]);
  expect(JSON.parse(devUrlConfig(1420))).toEqual({ build: { devUrl: "http://localhost:1420" } });
});

test("given 1420 taken, the Tauri window loads the front from the chosen port 1421", () => {
  for (const platform of ["darwin", "linux"] as const) {
    const args = devArgs(["--", "--features", "example"], platform, 1421);
    const tauriConfig = args.indexOf("--config");

    expect(tauriConfig).toBeLessThan(args.indexOf("--"));
    expect(JSON.parse(args[tauriConfig + 1])).toEqual({
      build: { devUrl: "http://localhost:1421" },
    });
  }
});
