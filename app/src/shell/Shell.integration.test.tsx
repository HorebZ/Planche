// @vitest-environment happy-dom
import { expect, test } from "vitest";
import App from "@/App";
import { emptyFilters } from "@/components/ui/board-filter";
import { queryClient } from "@/ipc/queries";
import { usePreferences } from "@/stores/preferences";
import { useUi } from "@/stores/ui";
import {
  button,
  calls,
  click,
  fill,
  get,
  installMockBackend,
  key,
  render,
  selectProjectLayout,
  submit,
} from "@/test-support";

async function open(scenario: Parameters<typeof installMockBackend>[0] = "board") {
  const backend = installMockBackend(scenario);

  render(<App />, queryClient);

  await expect
    .poll(() => document.querySelectorAll('[data-slot="board-column"]').length)
    .toBe(scenario === "six-statuses" ? 6 : 5);

  return backend;
}

function menuItem(role: string, name: string) {
  const element = [...document.querySelectorAll<HTMLElement>(`[role="${role}"]`)].find(
    (item) => item.textContent?.trim() === name,
  );

  if (!element) {
    throw new Error(`Missing ${role}: ${name}`);
  }

  return element;
}

test("named view buttons update the current tab and retain each tab's view", async () => {
  await open();
  const views = get('fieldset[aria-label="Project views"]');

  expect([...views.querySelectorAll("button")].map((button) => button.textContent)).toEqual([
    "Board",
    "Planning",
  ]);
  expect(get('[role="tab"][aria-selected="true"]').textContent).toBe("Planche — v1.2 / Board");
  expect(document.querySelector('[aria-label^="GitHub view:"]')).toBeNull();
  const filters = { ...emptyFilters, statuses: ["todo"] };
  useUi.getState().setFilters(filters);
  click(button("Board", views));

  expect(useUi.getState().filters).toEqual(filters);
  click(button("Planning", views));

  await expect
    .poll(() => get('[role="tab"][aria-selected="true"]').textContent)
    .toBe("Planche — v1.2 / Planning");
  expect(button("Planning", views).getAttribute("aria-pressed")).toBe("true");
  const original = useUi.getState().activeBoardTab;
  click(button("New tab"));

  await expect
    .poll(() => get('[role="tab"][aria-selected="false"]').textContent)
    .toBe("Planche — v1.2 / Planning");
  key("Enter", get(`[data-tab-id="${original}"] [role="tab"]`));

  await expect.poll(() => button("Planning").getAttribute("aria-pressed")).toBe("true");
  expect(useUi.getState().viewId).toBe("PVTV_2");
});

test("layouts and collapsed groups remain independent between projects and GitHub views", async () => {
  await open();

  await selectProjectLayout("List");

  expect(document.querySelectorAll('[data-slot="issue-list-row"]')).toHaveLength(17);
  click(get('[data-slot="issue-list-group"]:nth-child(2) [data-slot="issue-list-toggle"]'));

  expect(document.querySelectorAll('[data-slot="issue-list-row"]')).toHaveLength(14);

  click(button("API Gateway"));

  await expect.poll(() => button("Board").getAttribute("aria-pressed")).toBe("true");
  click(button("Planche — v1.2"));

  await expect
    .poll(() => document.querySelectorAll('[data-slot="issue-list-row"]').length)
    .toBe(14);
  click(button("Planning"));

  await expect.poll(() => button("Planning").getAttribute("aria-pressed")).toBe("true");
  await selectProjectLayout("List");

  expect(document.querySelectorAll('[data-slot="issue-list-row"]')).toHaveLength(17);
  expect(
    Object.values(usePreferences.getState().views).map((view) => view.collapsedGroups),
  ).toContainEqual(["todo"]);
});

test("status filters share counts across layouts and clear empty results", async () => {
  await open("six-statuses");

  key("f");
  await expect.poll(() => document.querySelector('[role="menuitemcheckbox"]')).not.toBeNull();
  click(menuItem("menuitemcheckbox", "Todo"));
  key("Escape", get('[role="menu"]'));
  await selectProjectLayout("List");

  expect(document.querySelectorAll('[data-slot="issue-list-row"]')).toHaveLength(3);
  expect(get("main header").textContent).toContain("3/17 issues");

  key("f");
  await expect.poll(() => document.querySelector('[role="menuitemcheckbox"]')).not.toBeNull();
  click(menuItem("menuitemcheckbox", "Cancelled"));
  click(menuItem("menuitemcheckbox", "Todo"));
  key("Escape", get('[role="menu"]'));

  expect(document.body.textContent).toContain("No issues match these filters");
  expect(get("main header").textContent).toContain("0/17 issues");

  click(button("Clear filters"));

  expect(document.querySelectorAll('[data-slot="issue-list-row"]')).toHaveLength(17);
});

test("search clears status filters and reveals a result in a collapsed List group", async () => {
  await open();
  await selectProjectLayout("List");

  const done = get('[data-slot="issue-list-group"]:nth-child(5)');

  click(get('[data-slot="issue-list-toggle"]', done));
  key("f");
  await expect.poll(() => document.querySelector('[role="menuitemcheckbox"]')).not.toBeNull();
  click(menuItem("menuitemcheckbox", "Todo"));
  click(menuItem("menuitemcheckbox", "bug"));
  key("Escape", get('[role="menu"]'));
  key("k", document, { metaKey: true });

  await expect.poll(() => document.querySelector('[role="combobox"]')).not.toBeNull();
  fill(get('[role="combobox"]'), "Onboarding: token validation");

  await expect
    .poll(() => document.querySelector('[role="option"][data-value$="PVTI_220"]'))
    .not.toBeNull();
  click(get('[role="option"][data-value$="PVTI_220"]'));

  expect(useUi.getState().filters).toEqual(emptyFilters);
  expect(get('[data-slot="issue-list-toggle"]', done).getAttribute("aria-expanded")).toBe("true");
  expect(document.activeElement).toBe(get('[data-item-id="PVTI_220"]'));
  await expect
    .poll(() => document.body.textContent)
    .toContain("Filters cleared to show the search result");
});

test("combined filters keep their options, share Board/List results and reset through chips", async () => {
  const backend = await open();
  const source = structuredClone(backend.getBoard());

  key("f");
  await expect.poll(() => document.querySelector('[role="menuitemcheckbox"]')).not.toBeNull();

  for (const name of ["Me (camille-r)", "bug"]) {
    click(menuItem("menuitemcheckbox", name));
  }

  expect(get("main header").textContent).toContain("0/17 issues");

  for (const name of ["feature", "design", "planche/app"]) {
    click(menuItem("menuitemcheckbox", name));
  }

  expect(menuItem("menuitemcheckbox", "planche/sync")).toBeDefined();
  key("Escape", get('[role="menu"]'));

  const ids = (slot: string) =>
    [...document.querySelectorAll<HTMLElement>(`[data-slot="${slot}"]`)].map(
      (card) => card.dataset.itemId,
    );
  const expected = ["PVTI_214", "PVTI_226", "PVTI_231", "PVTI_229"];

  expect(get("main header").textContent).toContain("4/17 issues");
  await selectProjectLayout("List");

  expect(ids("issue-list-row")).toEqual(expected);
  click(button("Remove assignee filter: Me (camille-r)"));

  expect(ids("issue-list-row")).toHaveLength(8);
  click(button("Clear filters"));

  expect(ids("issue-list-row")).toHaveLength(17);
  expect(useUi.getState().filters).toEqual(emptyFilters);
  expect(backend.getBoard()).toEqual(source);
  expect(calls.dispatch_intent).toBeUndefined();
});

test.each(["board", "empty"] as const)(
  "%s creates a draft in the requested column in both layouts",
  async (scenario) => {
    const backend = await open(scenario);

    for (const layout of ["Board", "List"] as const) {
      await selectProjectLayout(layout);
      click(button("Add draft to Todo"));

      const input = get<HTMLInputElement>('[aria-label="Draft title"]');

      expect(document.activeElement).toBe(input);
      fill(input, `Draft from ${layout}`);
      submit(input);

      await expect.poll(() => document.querySelector('[aria-label="Draft title"]')).toBeNull();
      expect(backend.getBoard()?.columns[1].cards[0]).toMatchObject({
        kind: "draft",
        title: `Draft from ${layout}`,
      });
    }

    expect(calls.dispatch_intent).toBe(2);
  },
);

test("adding a draft expands a collapsed List group", async () => {
  await open();
  await selectProjectLayout("List");

  const group = get('[data-slot="issue-list-group"]:nth-child(2)');
  const toggle = get('[data-slot="issue-list-toggle"]', group);

  click(toggle);
  click(button("Add draft to Todo", group));

  expect(toggle.getAttribute("aria-expanded")).toBe("true");
  expect(document.activeElement).toBe(get('[aria-label="Draft title"]', group));
});

test("Display hides properties in the list and persists the selected view preferences", async () => {
  await open("labels");
  await selectProjectLayout("List");
  key("Enter", button("Display"));

  await expect.poll(() => document.querySelectorAll('[role="menuitemcheckbox"]').length).toBe(3);

  for (const property of ["Repository", "Labels", "Assignees"]) {
    click(menuItem("menuitemcheckbox", property));
  }

  key("Escape", get('[role="menu"]'));

  expect(
    document.querySelectorAll('main [data-slot="label-chip"], main [data-slot="avatar-stack"]'),
  ).toHaveLength(0);
  expect(get('[data-item-id="PVTI_226"] [title="Created by HorebZ"]')).not.toBeNull();
  expect(get('[data-item-id="PVTI_226"]').textContent).toContain("#226");
  expect(get('[data-item-id="PVTI_226"]').textContent).not.toContain("app#226");
  expect(Object.values(usePreferences.getState().views)[0].hiddenProperties).toEqual([
    "repository",
    "labels",
    "assignees",
  ]);
  expect(localStorage.getItem("planche-ui-preferences")).toContain(
    '"hiddenProperties":["repository","labels","assignees"]',
  );
});

test("settings send sync preferences through IPC and save the theme", async () => {
  await open();
  click(button("Settings ⌘,"));

  await expect.poll(() => document.querySelector('[role="dialog"]')).not.toBeNull();
  click(button("15 min"));
  await expect.poll(() => calls.set_sync_prefs).toBe(1);
  await expect.poll(() => button("15 min").getAttribute("aria-checked")).toBe("true");
  click(button("Sync when the computer wakes up"));
  await expect.poll(() => calls.set_sync_prefs).toBe(2);
  click(button("Dark"));

  expect(document.documentElement.dataset.theme).toBe("dark");
  expect(usePreferences.getState().theme).toBe("dark");
  expect(button("15 min").getAttribute("aria-checked")).toBe("true");
  expect(button("Sync when the computer wakes up").getAttribute("aria-checked")).toBe("false");
});

test("high contrast applies to every theme and can be turned off", async () => {
  await open();
  click(button("Settings ⌘,"));

  await expect.poll(() => document.querySelector('[role="dialog"]')).not.toBeNull();
  click(button("High contrast"));

  for (const theme of ["Light", "Dark", "System"]) {
    click(button(theme));

    expect(document.documentElement.dataset.contrast).toBe("high");
    expect(document.documentElement.dataset.theme).toBe(
      theme === "System" ? undefined : theme.toLowerCase(),
    );
    expect(usePreferences.getState().highContrast).toBe(true);
  }

  click(button("High contrast"));

  expect(document.documentElement.dataset.contrast).toBeUndefined();
  expect(usePreferences.getState().highContrast).toBe(false);
});

test("the hide shortcut hides the current project from the board without closing it", async () => {
  await open();

  expect(key("H", get('[aria-label="Project view"]'), { metaKey: true, shiftKey: true })).toBe(
    false,
  );

  expect(usePreferences.getState().hiddenProjects["camille-r"]).toEqual(["PVT_planche"]);
  expect(document.querySelectorAll('[data-slot="board-column"]')).toHaveLength(5);
});

test("project colors update only their project, and hidden projects can be restored", async () => {
  await open();
  const original = useUi.getState().activeBoardTab;
  const originalColor = get(`[data-tab-id="${original}"] [data-slot="project-color"]`);

  expect(originalColor.className).toContain("bg-project-yellow");
  click(button("New tab"));
  click(button("API Gateway"));
  const current = useUi.getState().activeBoardTab;

  await expect
    .poll(() => get(`[data-tab-id="${current}"] [data-slot="project-color"]`).className)
    .toContain("bg-project-red");
  click(button("Change color for API Gateway"));

  await expect.poll(() => document.querySelectorAll('[role="dialog"] button').length).toBe(12);
  click(button("Blue"));

  expect(usePreferences.getState().projectColors["camille-r"]).toEqual({ PVT_api: "blue" });
  expect(get(`[data-tab-id="${current}"] [data-slot="project-color"]`).className).toContain(
    "bg-project-blue",
  );
  expect(originalColor.className).toContain("bg-project-yellow");
  key("Enter", get(`[data-tab-id="${original}"] [role="tab"]`));

  expect(get(`[data-tab-id="${current}"] [data-slot="project-color"]`).className).toContain(
    "bg-project-blue",
  );

  key("h", button("Design system"), { metaKey: true, shiftKey: true });

  expect(usePreferences.getState().hiddenProjects["camille-r"]).toEqual(["PVT_design"]);
  click(button("1 hidden"));
  click(button("Show Design system in sidebar"));

  expect(usePreferences.getState().hiddenProjects["camille-r"]).toEqual([]);
  expect(button("Design system")).toBeDefined();
});

test("copy link uses the native clipboard command", async () => {
  await open();
  await selectProjectLayout("List");
  const card = get('[data-item-id="PVTI_226"]');

  card.focus();
  await expect.poll(() => useUi.getState().selectedId).toBe("PVTI_226");
  key("C", card, { metaKey: true, shiftKey: true });

  await expect.poll(() => calls.copy_to_clipboard).toBe(1);
});
