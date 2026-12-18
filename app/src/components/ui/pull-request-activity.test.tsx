// @vitest-environment happy-dom
import { act, useState } from "react";
import { flushSync } from "react-dom";
import { expect, test, vi } from "vitest";
import type { PullRequestAction, PullRequestFile, PullRequestPatch } from "@/ipc/bindings.types";
import { button, click, fill, get, render } from "@/test-support";
import { PullRequestDiff } from "./pull-request-activity";

const patch = (path: string, overrides: Partial<PullRequestPatch> = {}): PullRequestPatch => ({
  path,
  previous_path: null,
  additions: 2,
  deletions: 1,
  patch: "@@ -1,2 +1,3 @@\n keep\n-old\n+new\n+more",
  generated: false,
  ...overrides,
});

const file = (path: string, viewed: boolean): PullRequestFile => ({
  path,
  additions: 2,
  deletions: 1,
  test: false,
  generated: false,
  viewed,
});

const patches = [
  patch("src/sync/engine.rs", { additions: 12, deletions: 3 }),
  patch("db/migrations/0004_reviews.sql", { additions: 20, deletions: 0 }),
  patch("db/migrations/0005_files.sql"),
  patch("README.md"),
];

function renderDiff({
  files = [],
  act: send = async () => {},
  list = patches,
}: {
  files?: PullRequestFile[];
  act?: (action: PullRequestAction) => Promise<unknown>;
  list?: PullRequestPatch[];
} = {}) {
  const actions = { act: send, busy: false, sourceUrl: "", onOpenLink: () => {} };
  let reload: (files: PullRequestFile[]) => void = () => {};

  function Diff() {
    const [current, setCurrent] = useState(files);
    reload = (next) => flushSync(() => setCurrent(next));

    return (
      <PullRequestDiff
        patches={list}
        files={current}
        threads={[]}
        actions={actions}
      />
    );
  }

  render(<Diff />);

  /** GitHub sends the files of the detail again. */
  return { reload: (next: PullRequestFile[]) => reload(next) };
}

const links = () => [...document.querySelectorAll<HTMLElement>('[data-slot="diff-file-link"]')];
const link = (path: string) => get(`[data-slot="diff-file-link"][title="${path}"]`);
const section = (path: string) => get(`[data-slot="diff-file"][aria-label="${path}"]`);
const reviewed = (path: string) => get('[data-slot="checkbox"]', section(path));

test("a pull request of 4 files lists them with their name, folder and lines, and a click scrolls the diff to the file", () => {
  const scroll = vi.fn();
  vi.spyOn(HTMLElement.prototype, "scrollIntoView").mockImplementation(function (
    this: HTMLElement,
  ) {
    scroll(this.getAttribute("aria-label"));
  });
  renderDiff();

  expect(links().map((entry) => entry.textContent)).toEqual([
    "engine.rssrc/sync+12−3",
    "0004_reviews.sqldb/migrations+20−0",
    "0005_files.sqldb/migrations+2−1",
    "README.md+2−1",
  ]);

  click(link("db/migrations/0005_files.sql"));

  expect(scroll).toHaveBeenCalledWith("db/migrations/0005_files.sql");
});

test("Filter files… with migrations keeps only the files whose path contains the word", () => {
  renderDiff();

  fill(get<HTMLInputElement>('input[placeholder="Filter files…"]'), "migrations");

  expect(links().map((entry) => entry.title)).toEqual([
    "db/migrations/0004_reviews.sql",
    "db/migrations/0005_files.sql",
  ]);
});

test("checking Reviewed folds the file, marks its row and marks the file as viewed on GitHub", () => {
  const sent: PullRequestAction[] = [];
  renderDiff({
    act: async (action) => {
      sent.push(action);
    },
  });
  expect(
    get("button[aria-expanded]", section("src/sync/engine.rs")).getAttribute("aria-expanded"),
  ).toBe("true");

  click(reviewed("src/sync/engine.rs"));

  expect(sent).toEqual([{ type: "view", path: "src/sync/engine.rs", viewed: true }]);
  expect(reviewed("src/sync/engine.rs").getAttribute("aria-checked")).toBe("true");
  expect(
    get("button[aria-expanded]", section("src/sync/engine.rs")).getAttribute("aria-expanded"),
  ).toBe("false");
  expect(section("src/sync/engine.rs").querySelector('[data-kind="add"]')).toBeNull();
  expect(link("src/sync/engine.rs").dataset.viewed).toBe("true");
  expect(get('[aria-label="Reviewed"]', link("src/sync/engine.rs"))).not.toBeNull();
});

test("a file viewed on GitHub arrives checked and folded", () => {
  renderDiff({ files: [file("README.md", true), file("src/sync/engine.rs", false)] });

  expect(reviewed("README.md").getAttribute("aria-checked")).toBe("true");
  expect(get("button[aria-expanded]", section("README.md")).getAttribute("aria-expanded")).toBe(
    "false",
  );
  expect(link("README.md").dataset.viewed).toBe("true");
  expect(reviewed("src/sync/engine.rs").getAttribute("aria-checked")).toBe("false");
});

test("a file changed since you checked it arrives unchecked, as on GitHub, and opens again", () => {
  const { reload } = renderDiff({ files: [file("README.md", true)] });
  expect(reviewed("README.md").getAttribute("aria-checked")).toBe("true");

  // GitHub reports DISMISSED, which the core reads as not viewed.
  reload([file("README.md", false)]);

  expect(reviewed("README.md").getAttribute("aria-checked")).toBe("false");
  expect(get("button[aria-expanded]", section("README.md")).getAttribute("aria-expanded")).toBe(
    "true",
  );
  expect(link("README.md").dataset.viewed).toBeUndefined();
});

test("a refused Reviewed box goes back to unchecked", async () => {
  renderDiff({ act: () => Promise.reject(new Error("refused")) });

  await act(async () => {
    click(reviewed("README.md"));
  });

  expect(reviewed("README.md").getAttribute("aria-checked")).toBe("false");
});

test("checking two files in a row keeps the second checked and folded while the first one reloads the detail", async () => {
  const pending = new Map<string, { resolve: () => void; reject: (error: Error) => void }>();
  const { reload } = renderDiff({
    files: [file("README.md", false), file("src/sync/engine.rs", false)],
    act: (action) =>
      new Promise<void>((resolve, reject) => {
        if (action.type === "view") {
          pending.set(action.path, { resolve, reject });
        }
      }),
  });
  const folded = (path: string) =>
    reviewed(path).getAttribute("aria-checked") === "true" &&
    get("button[aria-expanded]", section(path)).getAttribute("aria-expanded") === "false";

  click(reviewed("README.md"));
  click(reviewed("src/sync/engine.rs"));

  // GitHub confirms README.md, and the detail comes back before engine.rs is confirmed.
  await act(async () => pending.get("README.md")?.resolve());
  reload([file("README.md", true), file("src/sync/engine.rs", false)]);

  expect(folded("src/sync/engine.rs")).toBe(true);
  expect(folded("README.md")).toBe(true);

  await act(async () => pending.get("src/sync/engine.rs")?.resolve());

  expect(folded("src/sync/engine.rs")).toBe(true);

  reload([file("README.md", true), file("src/sync/engine.rs", true)]);

  expect(folded("README.md")).toBe(true);
  expect(folded("src/sync/engine.rs")).toBe(true);
});

test("a refused second box goes back alone while the first one is still on its way", async () => {
  const pending = new Map<string, { resolve: () => void; reject: (error: Error) => void }>();
  renderDiff({
    act: (action) =>
      new Promise<void>((resolve, reject) => {
        if (action.type === "view") {
          pending.set(action.path, { resolve, reject });
        }
      }),
  });

  click(reviewed("README.md"));
  click(reviewed("src/sync/engine.rs"));
  await act(async () => pending.get("src/sync/engine.rs")?.reject(new Error("refused")));

  expect(reviewed("src/sync/engine.rs").getAttribute("aria-checked")).toBe("false");
  expect(reviewed("README.md").getAttribute("aria-checked")).toBe("true");
});

test("a lockfile or a generated types file is folded behind Generated files are not shown by default and Show diff", () => {
  renderDiff({
    list: [
      patch("bun.lock", { generated: true }),
      patch("src/__generated__/schema.ts", { generated: true }),
    ],
  });

  for (const path of ["bun.lock", "src/__generated__/schema.ts"]) {
    expect(section(path).textContent).toContain("Generated files are not shown by default");
    expect(section(path).querySelector('[data-kind="add"]')).toBeNull();
  }

  click(button("Show diff", section("bun.lock")));

  expect(section("bun.lock").textContent).not.toContain("Generated files are not shown by default");
  expect(section("bun.lock").querySelectorAll('[data-kind="add"]').length).toBe(2);
});
