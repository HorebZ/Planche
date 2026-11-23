import { expect, type Page, test } from "@playwright/test";

async function openRepository(page: Page) {
  await page.getByRole("button", { name: "Add repositories", exact: true }).click();
  const picker = page.getByRole("dialog", { name: "Add repositories" });
  await picker.getByRole("button", { name: "Add HorebZ/Planche", exact: true }).click();
  await expect(picker.getByRole("button", { name: "HorebZ/Planche already added" })).toBeDisabled();
  await picker.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("link", { name: "Open issues in HorebZ/Planche" }).click();
  await expect(page.getByRole("list", { name: "Repository issues" })).toBeVisible();
}

test("requires explicit confirmation and removes the deleted issue across views", async ({
  page,
}) => {
  await page.goto("/?mock=issue-deletion");
  const card = page.locator('[data-slot="issue-card"][data-item-id="PVTI_shared_deletion"]');
  await card.click();
  const detail = page.getByRole("article", { name: "Issue detail" });
  const trigger = detail.getByRole("button", { name: "Delete GitHub issue", exact: true });
  const dialog = page.getByRole("dialog", { name: "Delete GitHub issue" });

  await page.keyboard.press("Delete");
  await expect(card).toHaveCount(1);
  await trigger.click();
  await expect(dialog.getByText("HorebZ/Planche #122", { exact: true })).toBeVisible();
  await expect(dialog.getByText("Repository issue 122", { exact: true })).toBeVisible();
  await expect(dialog.getByText(/every Project that contains it/)).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(card).toHaveCount(1);

  await trigger.click();
  await dialog.getByRole("button", { name: "Delete issue on GitHub", exact: true }).click();
  await expect(card).toHaveCount(0);
  await expect(detail).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toHaveCount(0);
  await openRepository(page);
  await expect(page.getByRole("button", { name: /Open issue #122:/ })).toHaveCount(0);
});

test("Project write access does not grant deletion rights", async ({ page }) => {
  await page.goto("/?mock=board");
  await page.locator('[data-slot="issue-card"][data-item-id="PVTI_226"]').click();
  const detail = page.getByRole("article", { name: "Issue detail" });

  await expect(
    detail.getByRole("button", { name: "Remove from Project", exact: true }),
  ).toBeVisible();
  await expect(
    detail.getByRole("button", { name: "Delete GitHub issue", exact: true }),
  ).toHaveCount(0);
});

test("repository deletion preserves the issue when GitHub refuses it", async ({ page }) => {
  await page.goto("/?mock=issue-deletion-refused");
  await openRepository(page);
  const issue = page.getByRole("button", { name: /Open issue #122:/ });
  await issue.click();
  const detail = page.getByRole("article", { name: "Issue detail" });
  await detail.getByRole("button", { name: "Delete GitHub issue", exact: true }).click();
  await page
    .getByRole("dialog", { name: "Delete GitHub issue" })
    .getByRole("button", { name: "Delete issue on GitHub", exact: true })
    .click();

  await expect(page.getByText(/GitHub refused deletion/)).toBeVisible();
  await expect(detail.getByRole("heading", { name: "Repository issue 122" })).toBeVisible();
  await expect(issue).toHaveCount(1);
});
