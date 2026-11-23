import { expect, type Page, test } from "@playwright/test";

async function openDependencies(page: Page, scenario = "dependencies") {
  await page.goto(`/?mock=${scenario}`);
  await page.locator('[data-slot="issue-card"][data-item-id="PVTI_226"]').click();
  const section = page.getByRole("region", { name: "Dependencies", exact: true });
  await section.getByRole("button", { name: "Dependencies", exact: true }).click();
  return section;
}

test("paginates both directions independently and keeps cross-repo state and limited access visible", async ({
  page,
}) => {
  const section = await openDependencies(page);
  const incoming = section.getByRole("region", { name: "Blocked by", exact: true });
  const outgoing = section.getByRole("region", { name: "Blocking", exact: true });
  await expect(incoming.getByRole("listitem")).toHaveCount(1);
  await expect(incoming.getByRole("listitem").first()).toContainText("example/api #901");
  await expect(incoming.getByRole("listitem").first()).toContainText("Open");
  await expect(outgoing.getByRole("link", { name: "Roll out to customers" })).toBeVisible();
  await expect(
    outgoing.getByRole("button", { name: "Remove dependency with example/api #904" }),
  ).toHaveCount(0);

  await incoming.getByRole("button", { name: "Load more blocked by" }).click();
  await expect(incoming.getByRole("listitem")).toHaveCount(2);
  await expect(incoming.getByRole("listitem").last()).toContainText("Closed");
  await expect(incoming.getByText(/Some dependencies are unavailable/)).toBeVisible();

  await incoming.getByRole("link", { name: "Publish API" }).click();
  await expect(page.getByRole("heading", { name: "Publish API" })).toBeVisible();
  await page.getByRole("button", { name: "Close GitHub issue", exact: true }).click();
  await page
    .getByRole("dialog", { name: "Close GitHub issue" })
    .getByRole("button", { name: "Close as completed" })
    .click();
  await expect(
    page.getByRole("button", { name: "Reopen GitHub issue", exact: true }),
  ).toBeVisible();
  await page
    .getByRole("article", { name: "Issue detail" })
    .getByRole("button", { name: "Close detail" })
    .click();
  const blocker = incoming.getByRole("listitem").filter({ hasText: "Publish API" });
  await expect(blocker).toContainText("Closed");

  await blocker.getByRole("link", { name: "Publish API" }).click();
  await page.getByRole("button", { name: "Reopen GitHub issue", exact: true }).click();
  await page
    .getByRole("dialog", { name: "Reopen GitHub issue" })
    .getByRole("button", { name: "Reopen issue" })
    .click();
  await expect(page.getByRole("button", { name: "Close GitHub issue", exact: true })).toBeVisible();
  await page
    .getByRole("article", { name: "Issue detail" })
    .getByRole("button", { name: "Close detail" })
    .click();
  await expect(blocker).toContainText("Open");
});

test("adds by search or URL and removes only the selected relationship", async ({ page }) => {
  const section = await openDependencies(page);
  const incoming = section.getByRole("region", { name: "Blocked by", exact: true });
  await incoming.getByRole("button", { name: "Add blocker" }).click();
  const picker = page.getByRole("dialog", { name: "Add blocker" });
  await picker.getByRole("textbox", { name: "GitHub repository" }).fill("example/api");
  await picker
    .getByRole("textbox", { name: "Issue URL, number or title" })
    .fill("Update documentation");
  await picker.getByRole("button", { name: "Find issues" }).click();
  await picker.getByRole("button", { name: "Add example/api #903", exact: true }).click();
  await expect(picker).toBeHidden();

  await incoming.getByRole("button", { name: "Load more blocked by" }).click();
  await incoming.getByRole("button", { name: "Load more blocked by" }).click();
  await expect(incoming.getByRole("link", { name: "Update documentation" })).toBeVisible();
  await incoming.getByRole("button", { name: "Remove dependency with example/api #903" }).click();
  await expect(incoming.getByRole("link", { name: "Update documentation" })).toHaveCount(0);
  await expect(incoming.getByRole("link", { name: "Publish API" })).toBeVisible();

  const outgoing = section.getByRole("region", { name: "Blocking", exact: true });
  await outgoing.getByRole("button", { name: "Add blocked issue" }).click();
  const linkPicker = page.getByRole("dialog", { name: "Add blocked issue" });
  await linkPicker
    .getByRole("textbox", { name: "Issue URL, number or title" })
    .fill("https://github.com/example/api/issues/903");
  await linkPicker.getByRole("button", { name: "Find issues" }).click();
  await linkPicker.getByRole("button", { name: "Add example/api #903", exact: true }).click();
  await outgoing.getByRole("button", { name: "Load more blocking" }).click();
  await expect(outgoing.getByRole("link", { name: "Update documentation" })).toBeVisible();
});

test("retains a dependency after GitHub refuses removal", async ({ page }) => {
  const section = await openDependencies(page, "dependencies-refused");
  await section.getByRole("button", { name: "Remove dependency with example/api #901" }).click();
  await expect(page.getByText(/GitHub refused this dependency change/)).toBeVisible();
  await expect(section.getByRole("link", { name: "Publish API" })).toBeVisible();
  await expect(
    section.getByRole("button", { name: "Remove dependency with example/api #901" }),
  ).toBeEnabled();
});
