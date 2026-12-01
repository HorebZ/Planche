// @vitest-environment happy-dom

import { flushSync } from "react-dom";
import { expect, test, vi } from "vitest";
import App from "@/App";
import { draft } from "@/ipc/_fixtures/card.fixtures";
import { commands } from "@/ipc/bindings.types";
import { queryClient } from "@/ipc/queries";
import { useUi } from "@/stores/ui";
import { button, calls, click, fill, get, installMockBackend, render } from "@/test-support";

async function openDraft(
  scenario: Parameters<typeof installMockBackend>[0] = "board",
  body: string | null = "Original **description**",
) {
  const backend = installMockBackend(scenario);
  const board = backend.getBoard();
  if (!board) {
    throw new Error("Missing board fixture");
  }

  board.columns[1].cards.unshift(draft({ item_id: "PVTI_draft", title: "Original draft", body }));
  backend.setBoard(board);
  render(<App />, queryClient);
  await expect.poll(() => document.querySelectorAll('[data-slot="board-column"]').length).toBe(5);
  flushSync(() => useUi.getState().openDetail("PVTI_draft"));

  await expect.poll(() => get("h1").textContent).toBe("Original draft");
  return backend;
}

test.each(["board", "offline", "rollback"] as const)(
  "an inline title edit preserves the description and survives reopening in %s",
  async (scenario) => {
    const backend = await openDraft(scenario);
    const dispatch = vi.spyOn(commands, "dispatchIntent");
    expect(get('[aria-label="Description"] strong').textContent).toBe("description");
    expect(calls.refresh_issue_description ?? 0).toBe(0);

    click(button("Edit title"));
    fill(get<HTMLInputElement>('[aria-label="Draft title"]'), "Renamed draft");
    expect(document.querySelector("h1")).toBeNull();
    expect(document.querySelector("textarea")).toBeNull();
    expect(get('[aria-label="Description"] strong').textContent).toBe("description");
    click(button("Save title"));

    await expect.poll(() => document.querySelector('form[aria-label="Edit title"]')).toBeNull();
    await expect.poll(() => get("h1").textContent).toBe("Renamed draft");
    expect(dispatch).toHaveBeenCalledWith(
      expect.any(String),
      expect.objectContaining({ type: "update_draft", title: "Renamed draft", body: null }),
    );
    if (scenario === "rollback") {
      await expect
        .poll(() => get('[data-slot="issue-detail"]').textContent)
        .toContain("Could not update GitHub");
    } else if (scenario === "offline") {
      expect(get('[data-slot="issue-detail"]').textContent).toContain("Waiting for GitHub sync");
    }

    click(button("Close detail"));
    flushSync(() => useUi.getState().openDetail("PVTI_draft"));

    expect(get("h1").textContent).toBe("Renamed draft");
    expect(get('[aria-label="Description"] strong').textContent).toBe("description");
    expect(backend.getBoard()?.columns[1].cards[0].item_id).toBe("PVTI_draft");
  },
);

test("saving the draft description offline sends only the body and allows clearing it", async () => {
  await openDraft("offline");
  const dispatch = vi.spyOn(commands, "dispatchIntent");

  click(button("Edit title"));
  fill(get<HTMLInputElement>('[aria-label="Draft title"]'), "Renamed offline");
  click(button("Save title"));
  await expect.poll(() => get("h1").textContent).toBe("Renamed offline");

  click(button("Edit description"));
  expect(document.querySelector('[aria-label="Draft title"]')).toBeNull();
  expect(get("h1").textContent).toBe("Renamed offline");
  fill(get<HTMLTextAreaElement>("textarea"), "");
  click(button("Save description"));

  await expect
    .poll(() => get('[aria-label="Description"]').textContent)
    .toContain("No description provided.");
  expect(dispatch).toHaveBeenCalledWith(
    expect.any(String),
    expect.objectContaining({ type: "update_draft", title: null, body: "" }),
  );
  expect(get("h1").textContent).toBe("Renamed offline");
});

test("a refused title save preserves the input and cancel restores the heading", async () => {
  await openDraft();
  click(button("Edit title"));
  const title = get<HTMLInputElement>('[aria-label="Draft title"]');
  fill(title, "   ");
  expect(button("Save title").disabled).toBe(true);
  fill(title, "Unsaved title");
  vi.spyOn(commands, "dispatchIntent").mockResolvedValue({
    type: "rejected",
    error: { kind: "Cache", message: "Disk full" },
  });

  click(button("Save title"));

  await expect
    .poll(() => document.querySelector('form[aria-label="Edit title"] [role="alert"]')?.textContent)
    .toBe("Disk full");
  expect(title.value).toBe("Unsaved title");
  click(button("Cancel"));
  expect(get("h1").textContent).toBe("Original draft");
  expect(get('[aria-label="Description"] strong').textContent).toBe("description");
});

test.each(["readonly-project", "uncached-body"] as const)(
  "the draft description can be edited only when permitted and cached in %s",
  async (state) => {
    await openDraft(
      state === "readonly-project" ? state : "board",
      state === "uncached-body" ? null : "Saved body",
    );

    expect(
      [...document.querySelectorAll("button")].some(
        (button) => button.textContent === "Edit title",
      ),
    ).toBe(state === "uncached-body");
    expect(
      [...document.querySelectorAll("button")].some(
        (button) => button.textContent === "Edit description",
      ),
    ).toBe(false);
  },
);
