import { expect, test } from "@playwright/test";

test("closes and reopens a repository issue after confirmation", async ({ page }) => {
  await page.goto("/?mock=issue-deletion");
  await page.getByRole("button", { name: "Add repositories", exact: true }).click();
  const picker = page.getByRole("dialog", { name: "Add repositories" });
  await picker.getByRole("button", { name: "Add HorebZ/Planche", exact: true }).click();
  await expect(picker.getByRole("button", { name: "HorebZ/Planche already added" })).toBeDisabled();
  await picker.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("link", { name: "Open issues in HorebZ/Planche" }).click();
  await page.getByRole("button", { name: /Open issue #122:/ }).click();

  const detail = page.getByRole("article", { name: "Issue detail" });
  const close = detail.getByRole("button", { name: "Close GitHub issue", exact: true });
  const dialog = page.getByRole("dialog", { name: "Close GitHub issue" });
  await close.click();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(detail.getByText("Open", { exact: true })).toBeVisible();

  await close.click();
  await dialog.getByRole("button", { name: "Close as not planned" }).click();
  await expect(detail.getByText("Waiting for GitHub to confirm the issue state…")).toBeVisible();
  await expect(detail.getByText("Closed", { exact: true })).toBeVisible();

  await detail.getByRole("button", { name: "Reopen GitHub issue" }).click();
  await page
    .getByRole("dialog", { name: "Reopen GitHub issue" })
    .getByRole("button", { name: "Reopen issue" })
    .click();
  await expect(detail.getByText("Open", { exact: true })).toBeVisible();
});

test("a Project move changes GitHub state only for an explicitly mapped option", async ({
  page,
}) => {
  await page.goto("/?mock=board");
  const card = page.locator('[data-slot="issue-card"][data-item-id="PVTI_226"]');
  await card.click();
  const detail = page.getByRole("article", { name: "Issue detail" });
  const status = detail.getByRole("button", { name: "Change project status" });
  await status.click();
  await page.getByPlaceholder("Change status…").fill("Done");
  await page.keyboard.press("Enter");
  await expect(status).toHaveText("Done");
  await expect(detail.getByText("Open", { exact: true })).toBeVisible();
  await page.keyboard.press("Escape");

  await page.getByRole("button", { name: "Issue state mapping" }).click();
  const mapping = page.getByRole("dialog", { name: "Issue state mapping" });
  await mapping.getByRole("combobox", { name: "Status: Todo" }).selectOption("completed");
  await mapping.getByRole("button", { name: "Save mappings" }).click();
  await expect(mapping).toHaveCount(0);

  await card.click();
  await status.click();
  await page.getByPlaceholder("Change status…").fill("Todo");
  await page.keyboard.press("Enter");
  await expect(status).toHaveText("Todo");
  await expect(detail.getByText("Closed", { exact: true })).toBeVisible();
});
