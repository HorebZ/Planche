import { useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { RefreshCw } from "lucide-react";
import { useState } from "react";
import { ShortcutSheet } from "@/command/ShortcutSheet";
import { Button } from "@/components/ui/button";
import {
  PullRequestDetail,
  PullRequestEmpty,
  PullRequestList,
  type PullRequestTab,
  type PullRequestView,
  visiblePullRequests,
} from "@/components/ui/pull-requests";
import {
  errorMessage,
  pullRequestDetailQuery,
  pullRequestPatchesQuery,
  pullRequestsQuery,
  useOpenProject,
  usePullRequestAction,
} from "@/ipc/queries";
import { shortcutLabel } from "@/keyboard/shortcuts";
import { useShortcuts } from "@/keyboard/useShortcuts";
import { cn } from "@/lib/cn";
import { usePreferences } from "@/stores/preferences";
import { useUi } from "@/stores/ui";
import { AppSidebar } from "./Sidebar";

export function PullRequestsShell({ account }: { account: string }) {
  const client = useQueryClient();
  const pulls = useQuery(pullRequestsQuery(account));
  const openProject = useOpenProject();
  const [tab, setTab] = useState<PullRequestTab>("review");
  const [view, setView] = useState<PullRequestView>("overview");
  const [selected, setSelected] = useState<string | null>(null);
  const expanded = usePreferences((state) => state.pullRequestGroups);
  const [revealed, setRevealed] = useState<string[]>([]);
  const listed = pulls.data ? visiblePullRequests(pulls.data, tab, expanded, revealed) : [];
  const pull = listed.find((entry) => entry.id === selected) ?? listed[0];
  const detail = useQuery({
    ...pullRequestDetailQuery(account, pull?.id ?? ""),
    enabled: Boolean(pull),
  });
  const patches = useQuery({
    ...pullRequestPatchesQuery(account, pull?.repository ?? "", pull?.number ?? 0),
    enabled: Boolean(pull) && view === "diff",
  });
  const action = usePullRequestAction(account, pull?.id ?? "");
  const refresh = () => {
    void pulls.refetch();
    void client.invalidateQueries({ queryKey: ["pull-request-detail", account] });
    void client.invalidateQueries({ queryKey: ["pull-request-patches", account] });
  };
  const move = (step: number) => {
    const next = pull && listed[listed.indexOf(pull) + step];

    if (next) {
      setSelected(next.id);
      document.querySelector<HTMLElement>(`[data-item-id="${CSS.escape(next.id)}"]`)?.focus();
    }
  };

  useShortcuts(
    {
      "card.next": () => move(1),
      "card.prev": () => move(-1),
      "card.github": () => pull && void openUrl(pull.url),
      "sync.now": refresh,
      "settings.open": () => useUi.getState().open({ type: "settings" }),
      "help.open": () => useUi.getState().open({ type: "help" }),
    },
    false,
  );

  return (
    <div className="flex h-screen overflow-hidden bg-bg-sunken">
      <AppSidebar
        projectId={null}
        syncedAt={pulls.dataUpdatedAt ? new Date(pulls.dataUpdatedAt).toISOString() : null}
        error={pulls.error ? errorMessage(pulls.error) : null}
        onSelect={(project) => {
          useUi.getState().selectProject(project);
          openProject.mutate(project);
        }}
      />
      <main className="my-2 mr-2 flex min-w-0 flex-1 gap-2">
        <div className="flex w-[clamp(260px,30vw,340px)] shrink-0 flex-col border-line border-l pl-2">
          <PullRequestList
            pulls={pulls.data ?? null}
            tab={tab}
            onTabChange={setTab}
            selected={pull?.id ?? null}
            onSelect={setSelected}
            expanded={expanded}
            onExpandedChange={usePreferences.getState().setPullRequestGroupExpanded}
            revealed={revealed}
            onReveal={(group) => setRevealed((groups) => [...groups, group])}
            action={
              <Button
                size="icon"
                variant="ghost"
                aria-label={`Refresh pull requests ${shortcutLabel("sync.now")}`}
                disabled={pulls.isFetching}
                onClick={refresh}
                className="size-7 text-fg-3"
              >
                <RefreshCw className={cn("size-3.5", pulls.isFetching && "animate-pl-spin")} />
              </Button>
            }
          />
        </div>
        <div className="flex min-w-0 flex-1 overflow-hidden rounded-xl bg-bg shadow-panel">
          {pull ? (
            <PullRequestDetail
              key={pull.id}
              pull={pull}
              // A refused detail keeps the summary of the list on screen.
              detail={detail.isError ? null : detail.data}
              awaitingReview={[
                ...(pulls.data?.review.entries ?? []),
                ...(pulls.data?.team_review.entries ?? []),
              ].some((entry) => entry.id === pull.id)}
              view={view}
              onViewChange={setView}
              patches={patches.isError ? null : patches.data}
              act={action.mutateAsync}
              busy={action.isPending}
              onOpenLink={(url) => void openUrl(url)}
            />
          ) : pulls.error && !pulls.data ? (
            <PullRequestEmpty>
              <p
                role="alert"
                className="max-w-[420px] break-words text-fg-2"
              >
                Could not load pull requests: {errorMessage(pulls.error)}
              </p>
              <Button
                disabled={pulls.isFetching}
                onClick={refresh}
              >
                Retry
              </Button>
            </PullRequestEmpty>
          ) : pulls.data ? (
            <PullRequestEmpty>
              <p>No pull request to show.</p>
            </PullRequestEmpty>
          ) : null}
        </div>
      </main>
      <ShortcutSheet />
    </div>
  );
}
