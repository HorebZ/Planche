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
  pullRequestPatches,
  pullRequests,
} from "@/ipc/_fixtures/pull-request.fixtures";
import { Row, Section, State } from "../kit";

function ListPreview({ state }: { state?: "empty" | "loading" }) {
  const [tab, setTab] = useState<PullRequestTab>("review");
  const [selected, setSelected] = useState<string | null>("PR_review");

  return (
    <div className="flex w-[340px] rounded-xl bg-bg-sunken p-2">
      <PullRequestList
        pulls={
          state === "loading"
            ? null
            : state === "empty"
              ? { review: [], team_review: [], created: [] }
              : pullRequests()
        }
        tab={tab}
        onTabChange={setTab}
        selected={selected}
        onSelect={setSelected}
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
            <State label="to review and created">
              <ListPreview />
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
