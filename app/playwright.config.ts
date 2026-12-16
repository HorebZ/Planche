import { defineConfig, devices } from "@playwright/test";
import { DEFAULT_DEV_PORT, DEV_PORT_ENV, findFreePort } from "../scripts/free-port";

// Workers re-evaluate this file: the port chosen by the main process reaches them through the environment.
process.env.PLANCHE_E2E_PORT ??= String(await findFreePort(DEFAULT_DEV_PORT));
const port = process.env.PLANCHE_E2E_PORT;

export default defineConfig({
  testDir: "src",
  fullyParallel: true,
  reporter: "list",
  use: {
    ...devices["Desktop Safari"],
    baseURL: process.env.BASE_URL ?? `http://localhost:${port}`,
    viewport: { width: 1600, height: 1000 },
  },
  projects: [
    {
      name: "webkit",
      testMatch: "**/*.e2e.ts",
      testIgnore: ["**/*.visual.e2e.ts", "**/*.perf.e2e.ts", "**/*.video.e2e.ts"],
    },
    { name: "visual", testMatch: "**/*.visual.e2e.ts" },
    { name: "perf", testMatch: "**/*.perf.e2e.ts" },
    { name: "video", testMatch: "**/*.video.e2e.ts" },
  ],
  // Always its own server on a free port: a server already listening belongs to another copy of the app.
  webServer: {
    command: "bun run dev",
    url: `http://localhost:${port}/playground`,
    env: { [DEV_PORT_ENV]: port },
    reuseExistingServer: false,
  },
});
