import { expect, type Page, test } from "@playwright/test";

async function addDialog(page: Page) {
  await page.getByRole("button", { name: "Add existing item", exact: true }).click();

  return page.getByRole("dialog", { name: "Add existing item" });
}

test("finds an issue by repository and number, then reuses its card with the chosen status", async ({
  page,
}) => {
  await page.goto("/?mock=board");
  const dialog = await addDialog(page);
  await dialog.getByRole("textbox", { name: "Repository or GitHub URL" }).fill("planche/app");
  await dialog.getByRole("textbox", { name: "Title or number" }).fill("#226");
  await dialog.getByRole("button", { name: "Find items" }).click();

  await expect(
    dialog.getByRole("button", { name: /Show linked PRs in issue detail/ }),
  ).toBeVisible();
  await expect(dialog.getByText("This item already has a card in this Project.")).toBeVisible();
  await dialog.getByRole("button", { name: "Project status" }).click();
  await page.getByRole("menuitemradio", { name: "Done", exact: true }).click();
  await dialog.getByRole("button", { name: "Use existing card" }).click();
  await expect(dialog).toHaveCount(0);

  const card = page.locator('[data-slot="issue-card"][data-item-id="PVTI_226"]');
  await expect(card).toHaveCount(1);
  await expect(
    card.locator('xpath=ancestor::*[@data-slot="board-column"]').getByText("Done", { exact: true }),
  ).toBeVisible();
});

test("adds a pull request by URL and confirms permanent removal of its project fields", async ({
  page,
}) => {
  await page.goto("/?mock=board");
  const dialog = await addDialog(page);
  await dialog
    .getByRole("textbox", { name: "Repository or GitHub URL" })
    .fill("https://github.com/HorebZ/Planche/pull/910");
  await dialog.getByRole("button", { name: "Find items" }).click();
  await expect(dialog.getByRole("button", { name: /PR HorebZ\/Planche #910/ })).toBeVisible();
  await dialog.getByRole("button", { name: "Add to Project" }).click();

  const card = page.locator('[data-slot="issue-card"][data-item-id="PVTI_910"]');
  await card.click();
  const detail = page.getByRole("article", { name: "Issue detail" });
  const remove = page.getByRole("dialog", { name: "Remove from Project" });
  await detail.getByRole("button", { name: "Remove from Project", exact: true }).click();
  await expect(
    remove.getByText(/permanently removes this card’s Project fields and position/),
  ).toBeVisible();
  await expect(remove.getByText(/stays on GitHub and in any other Projects/)).toBeVisible();
  await remove.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(card).toHaveCount(1);

  await detail.getByRole("button", { name: "Remove from Project", exact: true }).click();
  await remove.getByRole("button", { name: "Remove from Project", exact: true }).click();
  await expect(card).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toHaveCount(0);
});
