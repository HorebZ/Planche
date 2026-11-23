import { expect, test } from "@playwright/test";
import type { Board } from "@/ipc/bindings.types";

test("creates an issue from a Project and retries only the addition", async ({ page }) => {
  await page.goto("/?mock=board");
  await page.getByRole("button", { name: "New issue", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "New GitHub issue" });

  await dialog.getByRole("textbox", { name: "Repository" }).fill("HorebZ/Planche");
  await dialog.getByRole("textbox", { name: "Title" }).fill("A real issue");
  await dialog.getByRole("textbox", { name: "Description" }).fill("Keep **Markdown**");
  await dialog.getByRole("button", { name: "Create issue" }).click();
  await expect(dialog.getByRole("link", { name: "Open issue on GitHub" })).toHaveAttribute(
    "href",
    "https://github.com/HorebZ/Planche/issues/900",
  );

  await dialog.getByRole("button", { name: "Add to Project", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Could not add the issue");
  await expect(dialog.getByRole("button", { name: "Create issue" })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Retry adding to Project" }).click();
  await expect(dialog.getByText("Issue added to the Project.")).toBeVisible();
});

test("creates an issue directly from the repository view", async ({ page }) => {
  await page.goto("/?mock=board");
  await page.getByRole("button", { name: "Add repositories", exact: true }).click();
  const picker = page.getByRole("dialog", { name: "Add repositories" });
  await picker.getByRole("button", { name: "Add HorebZ/Planche", exact: true }).click();
  await expect(picker.getByRole("button", { name: "HorebZ/Planche already added" })).toBeDisabled();
  await picker.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("link", { name: "Open issues in HorebZ/Planche" }).click();
  await page.getByRole("button", { name: "New issue", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "New GitHub issue" });

  await expect(dialog.getByRole("textbox", { name: "Repository" })).toHaveValue("HorebZ/Planche");
  await dialog.getByRole("textbox", { name: "Title" }).fill("Repository issue");
  await dialog.getByRole("button", { name: "Create issue" }).click();

  await expect(dialog.getByRole("link", { name: "Open issue on GitHub" })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Add to Project" })).toHaveCount(0);
});

test("converts a synced draft in place", async ({ page }) => {
  await page.goto("/?mock=board");
  await expect(page.locator('[data-slot="board-column"]')).toHaveCount(5);
  await page.evaluate(async () => {
    const backend = (
      window as unknown as {
        __planche: {
          getBoard: () => Board;
          setBoard: (board: Board) => void;
          emit: (name: string, payload: unknown) => Promise<void>;
        };
      }
    ).__planche;
    const board = structuredClone(backend.getBoard());
    board.columns[1].cards.unshift({
      kind: "draft",
      item_id: "PVTI_convert",
      id: "DI_convert",
      title: "Ready to convert",
      body: "Keep the description",
      edit_error: null,
      assignees: [],
      position: 0,
      pending: false,
      updated_by_sync: false,
    });
    backend.setBoard(board);
    await backend.emit("board-changed", { project_id: board.project.id });
  });
  const card = page.locator('[data-slot="issue-card"][data-item-id="PVTI_convert"]');
  await card.click();
  await page.getByRole("button", { name: "Convert draft", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Convert draft" });

  await dialog.getByRole("textbox", { name: "Repository" }).fill("HorebZ/Planche");
  await dialog.getByRole("button", { name: "Convert draft" }).click();

  await expect(dialog.getByRole("link", { name: "Open issue on GitHub" })).toBeVisible();
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  await expect(card).toContainText("Ready to convert");
  await expect(card).toContainText("#900");
});

test("preserves the title and description when GitHub requires an issue form", async ({ page }) => {
  await page.goto("/?mock=board");
  await page.getByRole("button", { name: "New issue", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "New GitHub issue" });
  const title = dialog.getByRole("textbox", { name: "Title" });
  const description = dialog.getByRole("textbox", { name: "Description" });
  await dialog.getByRole("textbox", { name: "Repository" }).fill("example/required-form");
  await title.fill("Draft title");
  await description.fill("Draft **Markdown**");

  await dialog.getByRole("button", { name: "Create issue" }).click();

  await expect(dialog.getByRole("link", { name: "Open issue form on GitHub" })).toBeVisible();
  await expect(title).toHaveValue("Draft title");
  await expect(description).toHaveValue("Draft **Markdown**");
});
