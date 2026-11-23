import { expect, test } from "@playwright/test";

test("classifies the Project without changing Status and refreshes after closing an issue", async ({
  page,
}) => {
  await page.goto("/?mock=dependency-board");
  await page.getByRole("button", { name: "Display", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Dependencies", exact: true }).click();
  const kanban = page.getByRole("region", { name: "Dependency kanban", exact: true });
  const lane = (name: string) => kanban.getByRole("region", { name, exact: true });
  const title = "Open Show linked PRs in issue detail";
  await expect(lane("Blocked").getByRole("button", { name: title })).toBeVisible();
  await expect(lane("Blocked").getByText("1 open blocker", { exact: true })).toBeVisible();
  await expect(
    lane("Closed").getByRole("button", { name: "Open Onboarding: token validation" }),
  ).toBeVisible();
  await expect(
    lane("To verify").getByRole("button", { name: "Open Column counter ignores filtered cards" }),
  ).toBeVisible();
  await expect(
    lane("Assigned").getByRole("button", { name: "Open Dark theme: label contrast" }),
  ).toBeVisible();
  await expect(
    lane("Available").getByRole("button", { name: "Open Export board as Markdown" }),
  ).toBeVisible();
  await expect(
    lane("Not applicable").getByRole("button", { name: "Open Release draft" }),
  ).toBeVisible();
  await expect(
    lane("Not applicable").getByRole("button", {
      name: "Open sync: exponential backoff on 502 errors",
    }),
  ).toBeVisible();
  await kanban.getByText("Dependency legend", { exact: true }).click();
  await expect(kanban.getByText("Open and unblocked, with an assignee.")).toBeVisible();

  await page.getByRole("button", { name: "Filter issues", exact: true }).click();
  await page.getByRole("menuitemcheckbox", { name: "Todo", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(
    lane("Available").getByRole("button", { name: "Open Export board as Markdown" }),
  ).toHaveCount(0);
  const card = lane("Blocked").getByRole("button", { name: title });
  await card.focus();
  await page.keyboard.press("Shift+ArrowRight");
  await page.keyboard.press("Space");
  await expect(page.locator('[data-slot="drag-help-bar"]')).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Change project status" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Change project status" })).toHaveText("Todo");
  await page.getByRole("button", { name: "Close GitHub issue", exact: true }).click();
  await page
    .getByRole("dialog", { name: "Close GitHub issue" })
    .getByRole("button", { name: "Close as completed" })
    .click();
  await expect(lane("Closed").getByRole("button", { name: title })).toBeVisible();
});

test("keeps the repository filter, verifies the next page, and exposes an interrupted verification", async ({
  page,
}) => {
  await page.goto("/?mock=dependency-board");
  await page.getByRole("button", { name: "Add repositories", exact: true }).click();
  const picker = page.getByRole("dialog", { name: "Add repositories", exact: true });
  await picker.getByRole("button", { name: "Add HorebZ/Planche", exact: true }).click();
  await expect(
    picker.getByRole("button", { name: "HorebZ/Planche already added", exact: true }),
  ).toBeDisabled();
  await picker.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("link", { name: "Open issues in HorebZ/Planche", exact: true }).click();
  await expect(page.getByRole("button", { name: "Open", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  const toolbar = page.locator('[data-slot="repository-toolbar"]');
  await toolbar.getByRole("button", { name: "Dependencies", exact: true }).click();
  const kanban = page.getByRole("region", { name: "Dependency kanban", exact: true });
  const lane = (name: string) => kanban.getByRole("region", { name, exact: true });
  await expect(
    lane("Blocked").getByRole("button", { name: "Open Repository issue 122" }),
  ).toBeVisible();
  await expect(lane("Closed").getByRole("listitem")).toHaveCount(0);
  await expect(kanban.getByRole("listitem")).toHaveCount(50);
  await page.getByRole("button", { name: "Load more issues", exact: true }).click();
  await expect(kanban.getByRole("listitem")).toHaveCount(82);
  await expect(lane("To verify").getByRole("listitem")).toHaveCount(0);

  await page.evaluate(() =>
    (
      window as unknown as { __planche: { setDependencyBoardOffline: (offline: boolean) => void } }
    ).__planche.setDependencyBoardOffline(true),
  );
  await page.getByRole("button", { name: "Refresh issues" }).click();
  await expect(kanban.getByText("Dependency verification could not reach GitHub.")).toBeVisible();
  await expect(lane("Available").getByRole("listitem")).toHaveCount(0);
  await expect(lane("To verify").getByRole("listitem")).not.toHaveCount(0);
  await expect(page.getByRole("button", { name: "Open", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});
