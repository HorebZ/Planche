import type {
  PullRequestDetail,
  PullRequestEntry,
  PullRequestGroup,
  PullRequestPatch,
  PullRequests,
} from "../bindings.types";
import { fixtureFactory } from "./factory";

export const pullRequestEntry = fixtureFactory<PullRequestEntry>({
  id: "PR_review",
  repository: "HorebZ/Planche",
  number: 91,
  title: "feat: show pull requests in a dedicated view",
  url: "https://github.com/HorebZ/Planche/pull/91",
  body: "## Problem\n\nReviews live in the browser.\n\n## Solution\n\nList them in Planche. See #1.",
  author: { login: "octocat", avatar_url: "" },
  state: "open",
  is_draft: false,
  updated_at: "2026-11-05T12:00:00Z",
  additions: 29,
  deletions: 3,
  changed_files: 4,
  base: "main",
  head: "feat/pull-requests",
  review_decision: "review_required",
  labels: [{ id: "L_feature", name: "feature", color: "0e8a16" }],
  reviews: [{ author: { login: "hubot", avatar_url: "" }, decision: "approved" }],
  checks: "success",
});

/** A group whose total is the number of its entries. */
export const pullRequestGroup = (entries: PullRequestEntry[] = []): PullRequestGroup => ({
  total: entries.length,
  entries,
});

export const pullRequests = fixtureFactory<PullRequests>({
  review: pullRequestGroup([pullRequestEntry()]),
  team_review: pullRequestGroup([
    pullRequestEntry({
      id: "PR_team",
      number: 92,
      title: "chore: drop the unused sync flag",
      url: "https://github.com/HorebZ/Planche/pull/92",
      review_decision: "changes_requested",
      reviews: [{ author: { login: "hubot", avatar_url: "" }, decision: "changes_requested" }],
      labels: [],
    }),
    pullRequestEntry({
      id: "PR_team_approved",
      number: 94,
      title:
        "docs(sync): explain how the pending mutation queue replays offline changes once the connection comes back",
      url: "https://github.com/HorebZ/Planche/pull/94",
      author: { login: "ada-l", avatar_url: "" },
      review_decision: "approved",
      labels: [],
    }),
  ]),
  reviewing: pullRequestGroup(),
  done: pullRequestGroup(),
  open: pullRequestGroup(),
  draft: pullRequestGroup([
    pullRequestEntry({
      id: "PR_created",
      number: 93,
      title: "fix: keep the card focus after a drop",
      url: "https://github.com/HorebZ/Planche/pull/93",
      author: { login: "u", avatar_url: "" },
      is_draft: true,
      review_decision: null,
      reviews: [],
      body: "",
    }),
  ]),
  merged: pullRequestGroup(),
  closed: pullRequestGroup(),
});

export const pullRequestDetail = fixtureFactory<PullRequestDetail>({
  id: "PR_review",
  state: "open",
  own: false,
  head: "4f2a9c1",
  can_merge: true,
  merge_method: "squash",
  can_close: true,
  can_reopen: false,
  pending_review: false,
  timeline: [
    {
      id: "C_1",
      kind: "commit",
      author: { login: "octocat", avatar_url: "" },
      created_at: "2026-11-05T09:00:00Z",
      body: "4f2a9c1 feat: list the pull requests",
    },
    {
      id: "R_1",
      kind: "changes_requested",
      author: { login: "ada-l", avatar_url: "" },
      created_at: "2026-11-05T10:00:00Z",
      body: "One name to change before the merge.",
    },
    {
      id: "IC_1",
      kind: "comment",
      author: { login: "octocat", avatar_url: "" },
      created_at: "2026-11-05T11:00:00Z",
      body: "Renamed in the last commit.",
    },
    {
      id: "R_2",
      kind: "approved",
      author: { login: "hubot", avatar_url: "" },
      created_at: "2026-11-05T12:00:00Z",
      body: null,
    },
  ],
  threads: [
    {
      id: "T_1",
      review: "R_1",
      path: "app/src/shell/PullRequests.tsx",
      line: 3,
      side: "right",
      resolved: false,
      outdated: false,
      can_reply: true,
      can_resolve: true,
      hunk: '@@ -1,3 +1,4 @@\n import { useState } from "react";\n+const listed = pulls.data;',
      comments: [
        {
          id: "RC_1",
          author: { login: "ada-l", avatar_url: "" },
          created_at: "2026-11-05T10:00:00Z",
          body: "`listed` hides what the list holds. Name it `pulls`.",
        },
      ],
    },
  ],
  reviewers: [
    { name: "hubot", avatar_url: "", kind: "user", state: "approved" },
    { name: "ada-l", avatar_url: "", kind: "user", state: "commented" },
    { name: "u", avatar_url: "", kind: "user", state: "pending" },
    { name: "Core", avatar_url: null, kind: "team", state: "pending" },
    { name: "cursor", avatar_url: "", kind: "agent", state: "commented" },
  ],
  checks: { state: "success", passed: 12, failed: 0, pending: 0, skipped: 30 },
  branch: "behind",
  files: [
    {
      path: "app/src/shell/PullRequests.tsx",
      additions: 18,
      deletions: 2,
      test: false,
      generated: false,
      viewed: false,
    },
    {
      path: "app/src/components/ui/pull-requests.tsx",
      additions: 7,
      deletions: 1,
      test: false,
      generated: false,
      viewed: false,
    },
    {
      path: "app/src/shell/PullRequests.test.tsx",
      additions: 3,
      deletions: 0,
      test: true,
      generated: false,
      viewed: false,
    },
    {
      path: "crates/planche-core/src/github/pull_requests.test.rs",
      additions: 1,
      deletions: 0,
      test: true,
      generated: false,
      viewed: false,
    },
  ],
  file_count: 4,
});

export const pullRequestPatches = (): PullRequestPatch[] => [
  {
    path: "app/src/shell/PullRequests.tsx",
    previous_path: null,
    additions: 2,
    deletions: 1,
    patch:
      '@@ -1,3 +1,4 @@\n import { useState } from "react";\n-const rows = [];\n+const rows = pulls.data;\n+const listed = pulls.data;\n export {};',
    generated: false,
  },
  {
    path: "app/src/assets/logo.png",
    previous_path: "app/src/assets/old-logo.png",
    additions: 0,
    deletions: 0,
    patch: null,
    generated: false,
  },
  {
    path: "bun.lock",
    previous_path: null,
    additions: 1,
    deletions: 1,
    patch: '@@ -1,2 +1,2 @@\n {\n-  "lockfileVersion": 0,\n+  "lockfileVersion": 1,',
    generated: true,
  },
];
