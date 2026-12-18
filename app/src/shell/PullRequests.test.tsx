// @vitest-environment happy-dom
import { expect, test } from "vitest";
import App from "@/App";
import { queryClient } from "@/ipc/queries";
import { usePreferences } from "@/stores/preferences";
import { button, calls, click, fill, get, installMockBackend, render } from "@/test-support";

const rows = () => document.querySelectorAll('[data-slot="pull-request-row"]');
const title = () => document.querySelector('[data-slot="pull-request-detail"] h1')?.textContent;

test("the sidebar opens the pull requests, a row shows its detail, and a project leaves the view", async () => {
  installMockBackend("board");
  render(<App />, queryClient);
  await expect.poll(() => document.querySelector('[data-slot="sidebar-link"]')).not.toBeNull();

  click(get('[data-slot="sidebar-link"]'));

  await expect.poll(() => rows().length).toBe(3);
  expect(get('[data-slot="sidebar-link"]').getAttribute("aria-current")).toBe("page");
  expect(title()).toBe("feat show pull requests in a dedicated view");
  await expect
    .poll(() => document.querySelector('[data-slot="pull-request-aside"]')?.textContent)
    .toContain("Implementation2");
  expect(get('[data-slot="pull-request-aside"]').textContent).toContain("Waiting for your review");
  expect(get('[data-slot="pull-request-aside"]').textContent).toContain("BranchBehind");

  click(get('[data-item-id="PR_team"]'));

  expect(title()).toBe("chore drop the unused sync flag");

  click(get('[data-tab="created"]'));

  expect(rows().length).toBe(1);
  expect(title()).toBe("fix keep the card focus after a drop");

  click(get('[data-slot="sidebar-item"]'));

  await expect.poll(() => document.querySelector('[data-slot="pull-request-list"]')).toBeNull();
  expect(get('[data-slot="sidebar-link"]').getAttribute("aria-current")).toBeNull();
});

test("a pull request shows its conversation, takes a comment and a review, and shows its diff", async () => {
  installMockBackend("board");
  render(<App />, queryClient);
  await expect.poll(() => document.querySelector('[data-slot="sidebar-link"]')).not.toBeNull();
  click(get('[data-slot="sidebar-link"]'));
  const timeline = () => document.querySelector('[data-slot="pull-request-timeline"]')?.textContent;

  await expect.poll(timeline).toContain("ada-lrequested changes");
  expect(get('[data-slot="review-thread"]').textContent).toContain("Name it pulls");
  expect(button("Comment").hasAttribute("disabled")).toBe(true);

  fill(get<HTMLTextAreaElement>('[data-slot="pull-request-composer"] textarea'), "Looks right.");
  click(button("Comment"));

  await expect.poll(timeline).toContain("youcommented");
  expect(timeline()).toContain("Looks right.");
  expect(get<HTMLTextAreaElement>('[data-slot="pull-request-composer"] textarea').value).toBe("");

  click(button("Approve"));

  await expect.poll(timeline).toContain("youapproved these changes");
  expect(calls.pull_request_action).toBe(2);

  click(get('[data-view="diff"]'));

  await expect.poll(() => document.querySelectorAll('[data-slot="diff-file"]').length).toBe(2);
  expect(document.querySelectorAll('[data-kind="add"]').length).toBe(2);
  expect(get('[data-slot="pull-request-diff"] [data-slot="review-thread"]').textContent).toContain(
    "Name it pulls",
  );

  click(get('[aria-label="Comment on line 2"]'));
  fill(get<HTMLTextAreaElement>('textarea[aria-label="Comment on line 2"]'), "Why?");
  click(button("Add review comment"));

  await expect.poll(() => calls.pull_request_action).toBe(3);
});

test("a collapsed group stays collapsed when the tab changes and when the app restarts", async () => {
  installMockBackend("board");
  render(<App />, queryClient);
  await expect.poll(() => document.querySelector('[data-slot="sidebar-link"]')).not.toBeNull();
  click(get('[data-slot="sidebar-link"]'));
  await expect.poll(() => rows().length).toBe(3);
  click(get('[data-tab="created"]'));
  const draft = () => get('[data-group="draft"] [data-slot="pull-request-group-toggle"]');

  click(draft());
  click(get('[data-tab="review"]'));
  click(get('[data-tab="created"]'));

  expect(draft().getAttribute("aria-expanded")).toBe("false");
  expect(rows().length).toBe(0);

  const saved = localStorage.getItem("planche-ui-preferences") ?? "";
  usePreferences.setState({ pullRequestGroups: {} });
  await expect.poll(() => draft().getAttribute("aria-expanded")).toBe("true");
  localStorage.setItem("planche-ui-preferences", saved);
  await usePreferences.persist.rehydrate();

  await expect.poll(() => draft().getAttribute("aria-expanded")).toBe("false");
  expect(rows().length).toBe(0);
});
