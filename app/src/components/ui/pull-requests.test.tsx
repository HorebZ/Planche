// @vitest-environment happy-dom
import { act, useState } from "react";
import { expect, test, vi } from "vitest";
import {
  pullRequestEntry,
  pullRequestGroup,
  pullRequests,
} from "@/ipc/_fixtures/pull-request.fixtures";
import type { PullRequests } from "@/ipc/bindings.types";
import { click, get, render } from "@/test-support";
import { PullRequestList, type PullRequestTab } from "./pull-requests";

function List({ pulls, tab = "review" }: { pulls: PullRequests; tab?: PullRequestTab }) {
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [revealed, setRevealed] = useState<string[]>([]);

  return (
    <PullRequestList
      pulls={pulls}
      tab={tab}
      onTabChange={() => {}}
      selected={null}
      onSelect={() => {}}
      expanded={expanded}
      onExpandedChange={(group, open) => setExpanded((groups) => ({ ...groups, [group]: open }))}
      revealed={revealed}
      onReveal={(group) => setRevealed((groups) => [...groups, group])}
    />
  );
}

const group = (id: string) => get(`[data-slot="pull-request-group"][data-group="${id}"]`);
const rows = (id: string) => group(id).querySelectorAll('[data-slot="pull-request-row"]');
const row = (id: string) => get(`[data-slot="pull-request-row"][data-item-id="${id}"]`);
const toggle = (id: string) => get('[data-slot="pull-request-group-toggle"]', group(id));

test("a pull request awaiting your review is in Needs your review with the open icon, its dimmed prefix and its age", () => {
  vi.setSystemTime(new Date("2026-11-05T15:00:00Z"));

  render(<List pulls={pullRequests()} />);

  expect(toggle("review").textContent).toBe("Needs your review1");
  expect(row("PR_review").querySelector('[aria-label="Open"]')?.getAttribute("class")).toContain(
    "text-success",
  );
  expect(row("PR_review").querySelector(".text-fg-3")?.textContent).toBe("feat ");
  expect(row("PR_review").querySelector("time")?.textContent).toBe("3h");
});

test("a pull request reviewed without approval is in You're reviewing, and an approved or closed one is in Done, collapsed by default", () => {
  const pulls = pullRequests({
    reviewing: pullRequestGroup([pullRequestEntry({ id: "PR_reviewing" })]),
    done: pullRequestGroup([
      pullRequestEntry({ id: "PR_approved" }),
      pullRequestEntry({ id: "PR_closed_after_review", state: "closed" }),
    ]),
  });

  render(<List pulls={pulls} />);

  expect(toggle("reviewing").textContent).toBe("You're reviewing1");
  expect(rows("reviewing")[0]?.getAttribute("data-item-id")).toBe("PR_reviewing");
  expect(toggle("done").textContent).toBe("Done2");
  expect(toggle("done").getAttribute("aria-expanded")).toBe("false");
  expect(rows("done")).toHaveLength(0);

  click(toggle("done"));

  expect([...rows("done")].map((pull) => pull.getAttribute("data-item-id"))).toEqual([
    "PR_approved",
    "PR_closed_after_review",
  ]);
});

test("a row shows a red cross for a failed check, a clock for a running one and a green check when all pass", () => {
  const pulls = pullRequests({
    review: pullRequestGroup([
      pullRequestEntry({ id: "PR_failed", checks: "failure" }),
      pullRequestEntry({ id: "PR_running", checks: "pending" }),
      pullRequestEntry({ id: "PR_passed", checks: "success" }),
      pullRequestEntry({ id: "PR_none", checks: null }),
    ]),
  });

  render(<List pulls={pulls} />);

  const mark = (id: string) => row(id).querySelector("[data-checks]");
  expect(mark("PR_failed")?.getAttribute("aria-label")).toBe("Checks failed");
  expect(mark("PR_failed")?.getAttribute("class")).toContain("text-danger");
  expect(mark("PR_running")?.getAttribute("aria-label")).toBe("Checks running");
  expect(mark("PR_running")?.getAttribute("class")).toContain("lucide-clock");
  expect(mark("PR_passed")?.getAttribute("aria-label")).toBe("Checks passed");
  expect(mark("PR_passed")?.getAttribute("class")).toContain("text-success");
  expect(mark("PR_none")).toBeNull();
});

test("a pull request of 4 files and +91 shows a lightning bolt whose tooltip reads Quick to review and 4 files +91 −0, unlike one of 6 files or over 200 lines", async () => {
  const pulls = pullRequests({
    review: pullRequestGroup([
      pullRequestEntry({ id: "PR_quick", changed_files: 4, additions: 91, deletions: 0 }),
      pullRequestEntry({ id: "PR_limit", changed_files: 5, additions: 150, deletions: 50 }),
      pullRequestEntry({ id: "PR_six_files", changed_files: 6, additions: 10, deletions: 0 }),
      pullRequestEntry({ id: "PR_long", changed_files: 2, additions: 180, deletions: 21 }),
    ]),
  });
  render(<List pulls={pulls} />);
  const bolt = (id: string) => row(id).querySelector<HTMLElement>('[data-slot="quick-to-review"]');

  expect(bolt("PR_limit")).not.toBeNull();
  expect(bolt("PR_six_files")).toBeNull();
  expect(bolt("PR_long")).toBeNull();

  await act(async () => {
    bolt("PR_quick")?.dispatchEvent(
      new PointerEvent("pointermove", { bubbles: true, pointerType: "mouse" }),
    );
    await vi.advanceTimersByTimeAsync(600);
  });

  await expect
    .poll(() => document.querySelector('[data-slot="tooltip-content"]')?.textContent)
    .toBe("Quick to review4 files +91 −0");
});

test("Merged shows 10 of 25 pull requests and Show 15 more, and Draft, Merged and Closed collapse on their title", () => {
  const merged = Array.from({ length: 25 }, (_, index) =>
    pullRequestEntry({ id: `PR_merged_${index}`, state: "merged" }),
  );
  const pulls = pullRequests({
    merged: pullRequestGroup(merged),
    closed: pullRequestGroup([pullRequestEntry({ id: "PR_closed", state: "closed" })]),
  });

  render(
    <List
      pulls={pulls}
      tab="created"
    />,
  );

  expect(toggle("merged").textContent).toBe("Merged25");
  expect(rows("merged")).toHaveLength(10);
  expect(get('[data-slot="pull-request-show-more"]', group("merged")).textContent).toBe(
    "Show 15 more",
  );

  click(get('[data-slot="pull-request-show-more"]', group("merged")));

  expect(rows("merged")).toHaveLength(25);
  expect(group("merged").querySelector('[data-slot="pull-request-show-more"]')).toBeNull();

  for (const id of ["draft", "merged", "closed"]) {
    click(toggle(id));

    expect(toggle(id).getAttribute("aria-expanded")).toBe("false");
    expect(rows(id)).toHaveLength(0);
  }
});

test("a pull request closed without merge has the closed icon, and a merged one the merged icon", () => {
  const pulls = pullRequests({
    merged: pullRequestGroup([pullRequestEntry({ id: "PR_merged", state: "merged" })]),
    closed: pullRequestGroup([pullRequestEntry({ id: "PR_closed", state: "closed" })]),
  });

  render(
    <List
      pulls={pulls}
      tab="created"
    />,
  );

  expect(rows("closed")[0]?.getAttribute("data-item-id")).toBe("PR_closed");
  expect(row("PR_closed").querySelector('[aria-label="Closed"]')?.getAttribute("class")).toContain(
    "text-danger",
  );
  expect(row("PR_merged").querySelector('[aria-label="Merged"]')?.getAttribute("class")).toContain(
    "text-status-review",
  );
});

test("a long title fades out before the lightning bolt, the checks and the age, without an ellipsis", () => {
  vi.setSystemTime(new Date("2026-11-05T15:00:00Z"));

  render(<List pulls={pullRequests()} />);

  const title = get('[data-slot="pull-request-title"]', row("PR_team_approved"));
  const marks = [
    get('[data-slot="quick-to-review"]', row("PR_team_approved")),
    get('[data-checks="success"]', row("PR_team_approved")),
    get("time", row("PR_team_approved")),
  ];

  expect(title.textContent).toBe(
    "docs(sync) explain how the pending mutation queue replays offline changes once the connection comes back",
  );
  expect(title.className).toContain("[mask-image:var(--pl-title-fade-mask)]");
  expect(title.className).not.toMatch(/\btruncate\b|text-ellipsis/);
  expect(row("PR_team_approved").textContent).not.toContain("…");
  for (const mark of marks) {
    expect(title.contains(mark)).toBe(false);
    expect(mark.getAttribute("class")).toContain("shrink-0");
  }
  expect(get("time", row("PR_team_approved")).textContent).toBe("3h");
});

const createdGroups = () =>
  [...document.querySelectorAll('[data-slot="pull-request-group"]')].map((section) =>
    section.getAttribute("data-group"),
  );

test("an open pull request out of draft is in Open, first in Created", () => {
  const pulls = pullRequests({
    open: pullRequestGroup([pullRequestEntry({ id: "PR_open" })]),
  });

  render(
    <List
      pulls={pulls}
      tab="created"
    />,
  );

  expect(createdGroups()[0]).toBe("open");
  expect(toggle("open").textContent).toBe("Open1");
  expect(rows("open")[0]?.getAttribute("data-item-id")).toBe("PR_open");
});

test("Created hides Open when you have no open pull request out of draft", () => {
  render(
    <List
      pulls={pullRequests()}
      tab="created"
    />,
  );

  expect(createdGroups()).toEqual(["draft"]);
});
