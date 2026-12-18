import { GitPullRequest } from "lucide-react";
import { useState } from "react";
import {
  PullRequestDetail,
  PullRequestEmpty,
  PullRequestList,
  type PullRequestTab,
} from "@/components/ui/pull-requests";
import { SidebarLink } from "@/components/ui/sidebar";
import {
  pullRequestDetail,
  pullRequestEntry,
  pullRequestGroup,
  pullRequestPatches,
  pullRequests,
} from "@/ipc/_fixtures/pull-request.fixtures";
import { Row, Section, State } from "../kit";

const merged = Array.from({ length: 12 }, (_, index) =>
  pullRequestEntry({
    id: `PR_merged_${index}`,
    number: 100 + index,
    title: `fix(sync): merged change ${index + 1}`,
    state: "merged",
    updated_at: "2026-11-01T12:00:00Z",
  }),
);
const groupedPulls = pullRequests({
  reviewing: pullRequestGroup([
    pullRequestEntry({
      id: "PR_reviewing",
      title:
        "refactor(board): split the column reducer into one reducer per drag phase and keep the drop animation",
      checks: "failure",
      changed_files: 6,
    }),
  ]),
  done: pullRequestGroup([
    pullRequestEntry({ id: "PR_done", title: "chore: bump tauri", state: "merged" }),
  ]),
  open: pullRequestGroup([
    pullRequestEntry({
      id: "PR_open",
      title: "feat(list): group pull requests",
      checks: "pending",
      additions: 340,
    }),
  ]),
  merged: { total: 25, entries: merged },
  closed: pullRequestGroup([
    pullRequestEntry({
      id: "PR_closed",
      title: "feat: try a sidebar badge",
      state: "closed",
      checks: null,
    }),
  ]),
});

function ListPreview({
  state,
  initialTab = "review",
}: {
  state?: "empty" | "loading";
  initialTab?: PullRequestTab;
}) {
  const [tab, setTab] = useState<PullRequestTab>(initialTab);
  const [selected, setSelected] = useState<string | null>("PR_review");
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [revealed, setRevealed] = useState<string[]>([]);
  const empty = pullRequestGroup();

  return (
    <div className="flex h-[520px] w-[340px] rounded-xl bg-bg-sunken p-2">
      <PullRequestList
        pulls={
          state === "loading"
            ? null
            : state === "empty"
              ? {
                  review: empty,
                  team_review: empty,
                  reviewing: empty,
                  done: empty,
                  open: empty,
                  draft: empty,
                  merged: empty,
                  closed: empty,
                }
              : groupedPulls
        }
        tab={tab}
        onTabChange={setTab}
        selected={selected}
        onSelect={setSelected}
        expanded={expanded}
        onExpandedChange={(group, open) => setExpanded((groups) => ({ ...groups, [group]: open }))}
        revealed={revealed}
        onReveal={(group) => setRevealed((groups) => [...groups, group])}
      />
    </div>
  );
}

export function PullRequestsPreview() {
  return (
    <Section
      id="pull-requests"
      title="Pull requests"
    >
      {() => (
        <div className="flex flex-col gap-5">
          <Row label="Sidebar link">
            {(["default", "hover", "focus", "active"] as const).map((state) => (
              <State
                key={state}
                label={state}
              >
                <div className="w-sidebar">
                  <SidebarLink
                    name="Pull requests"
                    icon={<GitPullRequest aria-hidden />}
                    active={state === "active"}
                    data-preview={state === "hover" || state === "focus" ? state : undefined}
                  />
                </div>
              </State>
            ))}
          </Row>
          <Row label="List">
            <State label="to review">
              <ListPreview />
            </State>
            <State label="created">
              <ListPreview initialTab="created" />
            </State>
            <State label="empty">
              <ListPreview state="empty" />
            </State>
            <State label="loading">
              <ListPreview state="loading" />
            </State>
          </Row>
          <State
            label="Detail · read-only"
            className="w-full"
          >
            <div className="flex h-[520px] w-full rounded-xl bg-bg shadow-panel">
              <PullRequestDetail
                pull={pullRequestEntry()}
                detail={pullRequestDetail()}
                awaitingReview
                onOpenLink={() => {}}
              />
            </div>
          </State>
          <State
            label="Detail · diff with a review thread and a file without a text diff"
            className="w-full"
          >
            <div className="flex h-[420px] w-full rounded-xl bg-bg shadow-panel">
              <PullRequestDetail
                pull={pullRequestEntry()}
                detail={pullRequestDetail()}
                view="diff"
                patches={pullRequestPatches()}
                onOpenLink={() => {}}
              />
            </div>
          </State>
          <State
            label="Detail · diff with a reviewed file and a folded lockfile"
            className="w-full"
          >
            <div className="flex h-[420px] w-full rounded-xl bg-bg shadow-panel">
              <PullRequestDetail
                pull={pullRequestEntry()}
                detail={pullRequestDetail({
                  files: [
                    {
                      path: "app/src/assets/logo.png",
                      additions: 0,
                      deletions: 0,
                      test: false,
                      generated: false,
                      viewed: true,
                    },
                  ],
                })}
                view="diff"
                patches={pullRequestPatches()}
                onOpenLink={() => {}}
              />
            </div>
          </State>
          <State
            label="Detail · own pull request with a pending review, then merged"
            className="w-full"
          >
            <div className="flex h-[520px] w-full rounded-xl bg-bg shadow-panel">
              <PullRequestDetail
                pull={pullRequestEntry()}
                detail={pullRequestDetail({ own: true, pending_review: true, can_merge: false })}
                onOpenLink={() => {}}
              />
              <PullRequestDetail
                pull={pullRequestEntry()}
                detail={pullRequestDetail({
                  state: "merged",
                  can_merge: false,
                  can_close: false,
                  threads: [{ ...pullRequestDetail().threads[0], resolved: true, outdated: true }],
                })}
                onOpenLink={() => {}}
              />
            </div>
          </State>
          <State
            label="Detail · loading, then failed checks and conflicts"
            className="w-full"
          >
            <div className="flex h-[420px] w-full rounded-xl bg-bg shadow-panel">
              <PullRequestDetail
                pull={pullRequestEntry()}
                onOpenLink={() => {}}
              />
              <PullRequestDetail
                pull={pullRequestEntry({ review_decision: "changes_requested", is_draft: true })}
                detail={pullRequestDetail({
                  reviewers: [
                    { name: "hubot", avatar_url: "", kind: "user", state: "changes_requested" },
                  ],
                  checks: { state: "failure", passed: 8, failed: 2, pending: 3, skipped: 4 },
                  branch: "conflicts",
                })}
                onOpenLink={() => {}}
              />
            </div>
          </State>
          <State
            label="Detail · nothing to show"
            className="w-full"
          >
            <div className="flex h-[160px] w-full rounded-xl bg-bg shadow-panel">
              <PullRequestEmpty>
                <p>No pull request to show.</p>
              </PullRequestEmpty>
            </div>
          </State>
        </div>
      )}
    </Section>
  );
}
