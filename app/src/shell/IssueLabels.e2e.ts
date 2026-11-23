import { expect, test } from "@playwright/test";

test("searches existing labels and applies separate additions and removals in a repository", async ({
  page,
}) => {
  await page.goto("/?mock=issue-deletion");
  await page.getByRole("button", { name: "Add repositories", exact: true }).click();
  const picker = page.getByRole("dialog", { name: "Add repositories" });
  await picker.getByRole("button", { name: "Add HorebZ/Planche", exact: true }).click();
  await expect(picker.getByRole("button", { name: "HorebZ/Planche already added" })).toBeDisabled();
  await picker.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("link", { name: "Open issues in HorebZ/Planche" }).click();
  await page.getByRole("button", { name: /Open issue #122:/ }).click();

  const detail = page.getByRole("article", { name: "Issue detail" });
  await detail.getByRole("button", { name: "Edit labels", exact: true }).click();
  const editor = page.getByRole("dialog", { name: "Edit GitHub labels" });
  const search = editor.getByRole("textbox", { name: "Search labels" });

  await expect(editor.getByRole("checkbox", { name: "bug", exact: true })).toBeChecked();
  await editor.getByRole("checkbox", { name: "bug", exact: true }).uncheck();
  await search.fill("DOC");
  await expect(editor.getByRole("checkbox", { name: "bug", exact: true })).toHaveCount(0);
  await editor.getByRole("checkbox", { name: "documentation", exact: true }).check();
  await search.clear();
  await editor.getByRole("checkbox", { name: "help", exact: true }).check();
  await editor.getByRole("button", { name: "Save labels" }).click();

  await expect(detail.getByText("Label changes pending…")).toBeVisible();
  await expect(detail.getByText("documentation", { exact: true })).toBeVisible();
  await expect(detail.getByText("help", { exact: true })).toBeVisible();
  await expect(detail.getByText("bug", { exact: true })).toHaveCount(0);
});
