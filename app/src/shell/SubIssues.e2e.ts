import { expect, type Page, test } from "@playwright/test";

async function openSubIssues(page: Page, scenario = "board") {
  await page.goto(`/?mock=${scenario}`);
  await page.locator('[data-slot="issue-card"][data-item-id="PVTI_226"]').click();
  const section = page.getByRole("region", { name: "Sub-issues", exact: true });
  await section.getByRole("button", { name: /^Sub-issues/ }).click();

  return section;
}

test("shows GitHub progress, opens the parent, and loads children in order", async ({ page }) => {
  const section = await openSubIssues(page);
  const children = section.getByRole("list", { name: "Child issues" }).getByRole("listitem");

  await expect(section.getByRole("button", { name: "Sub-issues 0/3" })).toBeVisible();
  await expect(children).toHaveCount(2);
  await section.getByRole("button", { name: "Load more sub-issues" }).click();
  await expect(children).toHaveText([
    /Finish documentation/,
    /Check the keyboard/,
    /Publish the release/,
  ]);

  await section.getByRole("link", { name: /Column counter ignores filtered cards/ }).click();
  await expect(
    page.getByRole("heading", { name: "Column counter ignores filtered cards" }),
  ).toBeVisible();
});

test("requires explicit reparenting, then reorders and detaches the confirmed child", async ({
  page,
}) => {
  const section = await openSubIssues(page);
  await section.getByRole("button", { name: "Add existing sub-issue" }).click();
  const picker = page.getByRole("dialog", { name: "Add existing sub-issue" });

  await picker
    .getByRole("textbox", { name: "Issue URL" })
    .fill("https://github.com/planche/app/issues/805");
  await picker.getByRole("button", { name: "Find issue" }).click();
  await expect(picker.getByText(/currently attached to.*Previous parent/)).toBeVisible();
  await expect(section.getByRole("link", { name: /Add the new example/ })).toHaveCount(0);
  await picker.getByRole("button", { name: "Replace parent" }).click();
  await expect(picker).toBeHidden();

  await section.getByRole("button", { name: "Load more sub-issues" }).click();
  const children = section.getByRole("list", { name: "Child issues" }).getByRole("listitem");
  await expect(children.last()).toContainText("Add the new example");
  await section.getByRole("button", { name: "Move planche/app #805 up" }).click();
  await expect(children.nth(2)).toContainText("Add the new example");

  await section.getByRole("button", { name: /^Sub-issues/ }).click();
  await section.getByRole("button", { name: /^Sub-issues/ }).click();
  await expect(children.nth(2)).toContainText("Add the new example");
  await section.getByRole("button", { name: "Detach planche/app #805" }).click();
  await expect(section.getByRole("link", { name: /Add the new example/ })).toHaveCount(0);
});

test("creates a child through the shared issue form", async ({ page }) => {
  const section = await openSubIssues(page);
  await section.getByRole("button", { name: "Create sub-issue" }).click();
  const dialog = page.getByRole("dialog", { name: "Create sub-issue" });

  await expect(dialog.getByRole("textbox", { name: "Repository" })).toHaveValue("planche/app");
  await dialog.getByRole("textbox", { name: "Title" }).fill("New related task");
  await dialog.getByRole("button", { name: "Create sub-issue" }).click();
  await expect(dialog.getByRole("link", { name: "Open issue on GitHub" })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Add to Project" })).toHaveCount(0);

  await dialog.getByRole("button", { name: "Done" }).click();
  await section.getByRole("button", { name: "Load more sub-issues" }).click();
  await expect(section.getByRole("link", { name: /New related task/ })).toBeVisible();
});

test("retains the confirmed relationship when GitHub refuses a change", async ({ page }) => {
  const section = await openSubIssues(page, "rollback");
  const child = section.getByRole("link", { name: /Finish documentation/ });

  await section.getByRole("button", { name: "Detach planche/app #802" }).click();

  await expect(page.getByText(/GitHub refused the sub-issue change/)).toBeVisible();
  await expect(child).toBeVisible();
  await expect(section.getByRole("button", { name: "Detach planche/app #802" })).toBeEnabled();
});
