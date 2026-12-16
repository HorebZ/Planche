import { createServer } from "node:net";

export const DEFAULT_DEV_PORT = 1420;

/** Environment variable through which the chosen port reaches Vite. */
export const DEV_PORT_ENV = "PLANCHE_DEV_PORT";

const LOOPBACK_HOSTS = ["127.0.0.1", "::1"];

type PortCheck = (port: number) => Promise<boolean>;

/** Returns the first port from `start` whose `width` consecutive ports are all free. */
export async function findFreePort(
  start = DEFAULT_DEV_PORT,
  {
    width = 1,
    isFree = isPortFree,
    attempts = 100,
  }: { width?: number; isFree?: PortCheck; attempts?: number } = {},
) {
  for (let port = start; port < start + attempts; port++) {
    let free = true;

    for (let offset = 0; offset < width && free; offset++) {
      free = await isFree(port + offset);
    }

    if (free) {
      return port;
    }
  }

  throw new Error(`No free port between ${start} and ${start + attempts - 1}`);
}

/** True when the port can be bound on every loopback address, so no other server answers on `localhost`. */
export async function isPortFree(port: number, hosts: string[] = LOOPBACK_HOSTS) {
  for (const host of hosts) {
    if (!(await canListen(port, host))) {
      return false;
    }
  }

  return true;
}

function canListen(port: number, host: string) {
  return new Promise<boolean>((resolve) => {
    const server = createServer();

    server.once("error", (error: NodeJS.ErrnoException) => {
      // A machine without IPv6 has no ::1 to collide on.
      resolve(error.code === "EADDRNOTAVAIL" || error.code === "EAFNOSUPPORT");
    });
    server.listen({ port, host, exclusive: true }, () => server.close(() => resolve(true)));
  });
}
