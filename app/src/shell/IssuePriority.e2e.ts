import { expect, test } from "@playwright/test";

test("sets and clears the selected Project field independently from organization priority", async ({
  page,
}) => {
  await page.goto("/?mock=priority");
  await page.locator('[data-slot="issue-card"][data-item-id="PVTI_226"]').click();
  await page.getByRole("button", { name: "Issue priority", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Issue priority" });
  await dialog.getByRole("combobox", { name: "Project field" }).selectOption("F_project_priority");
  await dialog.getByRole("combobox", { name: "Organization field" }).selectOption("F_org_priority");
  const project = dialog.getByRole("combobox", { name: "Project value" });
  const organization = dialog.getByRole("combobox", { name: "Organization value" });

  await expect(project).toHaveValue("P1");
  await expect(organization).toHaveValue("low");
  await project.selectOption("P2");
  await dialog.getByRole("button", { name: "Save project priority" }).click();
  await expect(project).toHaveValue("P2");
  await expect(organization).toHaveValue("low");

  await organization.selectOption("high");
  await dialog.getByRole("button", { name: "Save organization priority" }).click();
  await expect(organization).toHaveValue("high");
  await expect(project).toHaveValue("P2");

  await project.selectOption("");
  await dialog.getByRole("button", { name: "Save project priority" }).click();
  await expect(project).toHaveValue("");
  await expect(organization).toHaveValue("high");
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByRole("button", { name: "Change project status" })).toHaveText("Todo");
});

test("shows read-only organization fields and the absence of an organization source", async ({
  page,
}) => {
  await page.goto("/?mock=priority");
  await page.locator('[data-slot="issue-card"][data-item-id="PVTI_223"]').click();
  await page.getByRole("button", { name: "Issue priority", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Issue priority" });
  await dialog.getByRole("combobox", { name: "Organization field" }).selectOption("F_org_priority");
  await expect(dialog.getByText("Read-only", { exact: true })).toBeVisible();
  await expect(dialog.getByRole("combobox", { name: "Organization value" })).toBeDisabled();
  await expect(dialog.getByRole("button", { name: "Save organization priority" })).toHaveCount(0);

  await page.goto("/?mock=board");
  await page.locator('[data-slot="issue-card"][data-item-id="PVTI_226"]').click();
  await page.getByRole("button", { name: "Issue priority", exact: true }).click();
  await expect(dialog.getByText("No organization source for this issue.")).toBeVisible();
});
