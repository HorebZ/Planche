import { expect, test } from "bun:test";
import { devArgs } from "./dev";
import { cargoRunnerConfig } from "./macos-signing";

test("macOS inserts the signed runner among Cargo arguments", () => {
  const input = ["--no-watch", "--", "--features", "example"];

  expect(devArgs(input, "darwin").slice(6)).toEqual([
    "--no-watch",
    "--",
    "--config",
    cargoRunnerConfig(),
    "--features",
    "example",
  ]);
  expect(devArgs([], "darwin").slice(6)).toEqual(["--", "--config", cargoRunnerConfig()]);
  expect(input).toEqual(["--no-watch", "--", "--features", "example"]);
});

test("Linux forwards arguments without installing a signing runner", () => {
  const input = ["--no-watch", "--", "--features", "example"];

  expect(devArgs(input, "linux").slice(6)).toEqual(input);
  expect(devArgs([], "linux").slice(6)).toEqual([]);
});
