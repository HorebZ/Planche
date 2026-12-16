import { afterEach, expect, test } from "bun:test";
import { createServer, type Server } from "node:net";
import { findFreePort, isPortFree } from "./free-port";

const servers: Server[] = [];

afterEach(async () => {
  await Promise.all(
    servers.splice(0).map((server) => new Promise((resolve) => server.close(resolve))),
  );
});

function occupy(port: number, host: string) {
  return new Promise<void>((resolve, reject) => {
    const server = createServer();
    server.once("error", reject);
    server.listen({ port, host }, () => resolve());
    servers.push(server);
  });
}

const freeExcept =
  (...taken: number[]) =>
  async (port: number) =>
    !taken.includes(port);

test("given 1420 free, the dev server keeps 1420", async () => {
  expect(await findFreePort(1420, { isFree: freeExcept() })).toBe(1420);
});

test("given 1420 taken by another copy, the dev server picks 1421", async () => {
  expect(await findFreePort(1420, { isFree: freeExcept(1420) })).toBe(1421);
  expect(await findFreePort(1420, { isFree: freeExcept(1420, 1421, 1422) })).toBe(1423);
});

test("with an HMR socket, the next port must be free too", async () => {
  expect(await findFreePort(1420, { width: 2, isFree: freeExcept(1421) })).toBe(1422);
});

test("fails rather than searching forever", async () => {
  await expect(
    findFreePort(1420, { attempts: 3, isFree: freeExcept(1420, 1421, 1422) }),
  ).rejects.toThrow("No free port between 1420 and 1422");
});

test("a port bound on IPv4 loopback, as Vite does for localhost, is not free", async () => {
  const port = await findFreePort(43_000);
  expect(await isPortFree(port)).toBe(true);

  await occupy(port, "127.0.0.1");

  expect(await isPortFree(port)).toBe(false);
  expect(await findFreePort(port)).toBeGreaterThan(port);
});
