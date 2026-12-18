import {
  ArrowLeft,
  ArrowUpRight,
  Check,
  ChevronDown,
  ChevronRight,
  CircleCheck,
  CircleDashed,
  CircleX,
  Clock,
  GitMerge,
  GitPullRequest,
  GitPullRequestClosed,
  GitPullRequestDraft,
  MessageCircle,
  Plus,
  Users,
  X,
  Zap,
} from "lucide-react";
import type { ReactNode } from "react";
import { Avatar } from "@/components/ui/avatar";
import { Button } from "@/components/ui/button";
import { LabelChip } from "@/components/ui/label-chip";
import { Markdown } from "@/components/ui/markdown";
import {
  type PullRequestActions,
  PullRequestComposer,
  PullRequestDiff,
  PullRequestTimeline,
  shortAge,
} from "@/components/ui/pull-request-activity";
import { Skeleton } from "@/components/ui/skeleton";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { ViewButton } from "@/components/ui/view-button";
import type {
  BranchState,
  CheckState,
  PullRequestChecks,
  PullRequestDetail as PullRequestDetailData,
  PullRequestEntry,
  PullRequestFile,
  PullRequestPatch,
  PullRequestReviewer,
  PullRequests,
  ReviewDecision,
} from "@/ipc/bindings.types";
import { cn } from "@/lib/cn";

export type PullRequestTab = "review" | "created";
export type PullRequestView = "overview" | "diff";

const decisionLabels: Record<ReviewDecision, string> = {
  approved: "Approved",
  changes_requested: "Changes requested",
  review_required: "Review required",
};

/** `feat(scope): title` reads as a dimmed prefix and a title, as in a commit log. */
function splitTitle(title: string) {
  const match = title.match(/^([a-z]+(?:\([^)]*\))?!?):\s+(.+)$/i);

  return match ? { prefix: match[1], rest: match[2] } : { prefix: null, rest: title };
}

function DecisionMark({ decision }: { decision: ReviewDecision | null }) {
  if (decision === "approved") {
    return (
      <CircleCheck
        role="img"
        aria-label={decisionLabels.approved}
        className="size-3.5 shrink-0 text-success"
      />
    );
  }

  if (decision === "changes_requested") {
    return (
      <CircleX
        role="img"
        aria-label={decisionLabels.changes_requested}
        className="size-3.5 shrink-0 text-danger"
      />
    );
  }

  return null;
}

const stateIcons = {
  open: { Icon: GitPullRequest, label: "Open", className: "text-success" },
  draft: { Icon: GitPullRequestDraft, label: "Draft", className: "text-fg-3" },
  merged: { Icon: GitMerge, label: "Merged", className: "text-status-review" },
  closed: { Icon: GitPullRequestClosed, label: "Closed", className: "text-danger" },
};

function StateIcon({
  pull,
  decorative,
  className,
}: {
  pull: Pick<PullRequestEntry, "state" | "is_draft">;
  /** The state is already written next to the icon. */
  decorative?: boolean;
  className?: string;
}) {
  const {
    Icon,
    label,
    className: tone,
  } = stateIcons[pull.state === "open" && pull.is_draft ? "draft" : pull.state];

  return (
    <Icon
      role={decorative ? undefined : "img"}
      aria-label={decorative ? undefined : label}
      aria-hidden={decorative}
      className={cn("size-3.5 shrink-0", tone, className)}
    />
  );
}

const checkIcons: Record<CheckState, { Icon: typeof Check; label: string; className: string }> = {
  failure: { Icon: X, label: "Checks failed", className: "text-danger" },
  pending: { Icon: Clock, label: "Checks running", className: "text-fg-3" },
  success: { Icon: Check, label: "Checks passed", className: "text-success" },
};

function ChecksMark({ checks }: { checks: CheckState | null }) {
  if (!checks) {
    return null;
  }

  const { Icon, label, className } = checkIcons[checks];

  return (
    <Icon
      role="img"
      aria-label={label}
      data-checks={checks}
      className={cn("size-3.5 shrink-0", className)}
    />
  );
}

/** A pull request of 5 files and 200 changed lines at most reads in one sitting. */
export function quickToReview(
  pull: Pick<PullRequestEntry, "changed_files" | "additions" | "deletions">,
) {
  return pull.changed_files <= 5 && pull.additions + pull.deletions <= 200;
}

function QuickMark({ pull }: { pull: PullRequestEntry }) {
  if (!quickToReview(pull)) {
    return null;
  }

  const files = `${pull.changed_files} file${pull.changed_files === 1 ? "" : "s"}`;

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          data-slot="quick-to-review"
          role="img"
          aria-label={`Quick to review, ${files} +${pull.additions} −${pull.deletions}`}
          className="grid shrink-0 place-items-center"
        >
          <Zap
            aria-hidden
            className="size-3.5 text-fg-3"
          />
        </span>
      </TooltipTrigger>
      <TooltipContent className="pr-2">
        Quick to review
        <span className="tabular-nums opacity-70">
          {files} +{pull.additions} −{pull.deletions}
        </span>
      </TooltipContent>
    </Tooltip>
  );
}

function Title({ title }: { title: string }) {
  const { prefix, rest } = splitTitle(title);

  return (
    <>
      {prefix ? <span className="text-fg-3">{prefix} </span> : null}
      {rest}
    </>
  );
}

export type PullRequestGroupId = keyof PullRequests;

/** The groups of each tab, in the order of the list. */
export const pullRequestGroups: Record<
  PullRequestTab,
  { id: PullRequestGroupId; title: string }[]
> = {
  review: [
    { id: "review", title: "Needs your review" },
    { id: "team_review", title: "Needs review from your team" },
    { id: "reviewing", title: "You're reviewing" },
    { id: "done", title: "Done" },
  ],
  created: [
    { id: "open", title: "Open" },
    { id: "draft", title: "Draft" },
    { id: "merged", title: "Merged" },
    { id: "closed", title: "Closed" },
  ],
};

/** A group shows this many rows, then "Show N more". */
export const groupPageSize = 10;

/** Whether a group is open, given the groups the user opened or closed. */
export function groupExpanded(id: PullRequestGroupId, choices: Record<string, boolean>) {
  return choices[id] ?? id !== "done";
}

/** The rows on screen in a tab, in their order: collapsed groups and unrevealed rows are left out. */
export function visiblePullRequests(
  pulls: PullRequests,
  tab: PullRequestTab,
  expanded: Record<string, boolean>,
  revealed: string[],
) {
  return pullRequestGroups[tab].flatMap(({ id }) => {
    if (!groupExpanded(id, expanded)) {
      return [];
    }

    const entries = pulls[id].entries;

    return revealed.includes(id) ? entries : entries.slice(0, groupPageSize);
  });
}

/** The left pane: the pull requests to review, or the ones the viewer created. */
export function PullRequestList({
  pulls,
  tab,
  onTabChange,
  selected,
  onSelect,
  expanded,
  onExpandedChange,
  revealed,
  onReveal,
  action,
}: {
  /** `null` while the first load runs. */
  pulls: PullRequests | null;
  tab: PullRequestTab;
  onTabChange: (tab: PullRequestTab) => void;
  selected: string | null;
  onSelect: (id: string) => void;
  /** The groups the user opened or closed. The others keep their default. */
  expanded: Record<string, boolean>;
  onExpandedChange: (group: PullRequestGroupId, expanded: boolean) => void;
  /** The groups whose rows past the first page are shown. */
  revealed: string[];
  onReveal: (group: PullRequestGroupId) => void;
  /** The trailing control of the header, such as Refresh. */
  action?: ReactNode;
}) {
  const groups = pulls
    ? pullRequestGroups[tab]
        .map((group) => ({ ...group, ...pulls[group.id] }))
        .filter((group) => group.total > 0 || group.entries.length > 0)
    : [];
  const tabs = [
    {
      id: "review",
      name: "To review",
      count: pulls && pulls.review.total + pulls.team_review.total,
    },
    { id: "created", name: "Created", count: pulls && pulls.open.total + pulls.draft.total },
  ] as const;

  return (
    <TooltipProvider>
      <section
        data-slot="pull-request-list"
        aria-label="Pull requests"
        className="flex min-h-0 flex-1 flex-col"
      >
        <header
          data-tauri-drag-region
          className="flex h-9 shrink-0 items-center pr-1 pl-2.5"
        >
          <h1 className="flex-1 font-semibold">Pull requests</h1>
          {action}
        </header>
        <div className="flex shrink-0 gap-1.5 px-2 pt-1 pb-3">
          {tabs.map((entry) => (
            <ViewButton
              key={entry.id}
              data-tab={entry.id}
              aria-pressed={tab === entry.id}
              onClick={() => onTabChange(entry.id)}
              className="h-6 gap-1.5 px-2.5 text-md"
            >
              {entry.name}
              {entry.count ? <span className="text-fg-3 tabular-nums">{entry.count}</span> : null}
            </ViewButton>
          ))}
        </div>
        <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto overscroll-contain pb-2">
          {!pulls ? (
            <div
              aria-hidden
              className="flex flex-col gap-3 px-2.5 pt-1.5"
            >
              {[72, 58, 84, 64, 76].map((width) => (
                <Skeleton
                  key={width}
                  className="h-3.5"
                  style={{ width: `${width}%` }}
                />
              ))}
            </div>
          ) : groups.length === 0 ? (
            <p className="px-2.5 py-8 text-center text-fg-3">
              {tab === "review"
                ? "No pull request needs your review."
                : "You have no pull request."}
            </p>
          ) : null}
          {groups.map((group) => {
            const open = groupExpanded(group.id, expanded);
            const rows = revealed.includes(group.id)
              ? group.entries
              : group.entries.slice(0, groupPageSize);
            const more = group.entries.length - rows.length;
            const Chevron = open ? ChevronDown : ChevronRight;

            return (
              <section
                key={group.id}
                data-slot="pull-request-group"
                data-group={group.id}
                aria-label={group.title}
                className="flex flex-col gap-px"
              >
                <h2 className="flex">
                  <button
                    type="button"
                    data-slot="pull-request-group-toggle"
                    aria-expanded={open}
                    onClick={() => onExpandedChange(group.id, !open)}
                    className="flex h-6 items-center gap-1.5 rounded-sm px-2.5 font-medium text-fg-3 text-sm outline-none transition-colors hover:text-fg-2 focus-visible:shadow-ring"
                  >
                    {group.title}
                    <span className="tabular-nums">{group.total}</span>
                    <Chevron
                      aria-hidden
                      className="size-3"
                    />
                  </button>
                </h2>
                {open
                  ? rows.map((pull) => (
                      <button
                        key={pull.id}
                        type="button"
                        data-slot="pull-request-row"
                        data-item-id={pull.id}
                        aria-current={pull.id === selected ? "true" : undefined}
                        title={`${pull.repository}#${pull.number} · ${pull.title}`}
                        onClick={() => onSelect(pull.id)}
                        className="flex h-8 w-full shrink-0 items-center gap-2 rounded-md pr-2 pl-2.5 text-left outline-none transition-colors hover:bg-hover focus-visible:shadow-ring aria-[current=true]:bg-active"
                      >
                        <StateIcon pull={pull} />
                        <span
                          data-slot="pull-request-title"
                          className="min-w-0 flex-1 overflow-hidden whitespace-nowrap font-medium [mask-image:var(--pl-title-fade-mask)]"
                        >
                          <Title title={pull.title} />
                        </span>
                        <QuickMark pull={pull} />
                        <ChecksMark checks={pull.checks} />
                        <DecisionMark decision={pull.review_decision} />
                        {pull.author ? (
                          <Avatar
                            src={pull.author.avatar_url}
                            alt={pull.author.login}
                            size={16}
                          />
                        ) : null}
                        <time
                          dateTime={pull.updated_at}
                          className="w-6 shrink-0 text-right text-fg-3 text-sm tabular-nums"
                        >
                          {shortAge(pull.updated_at)}
                        </time>
                      </button>
                    ))
                  : null}
                {open && more > 0 ? (
                  <button
                    type="button"
                    data-slot="pull-request-show-more"
                    onClick={() => onReveal(group.id)}
                    className="flex h-8 w-full shrink-0 items-center gap-2 rounded-md pr-2 pl-2.5 text-left text-fg-2 outline-none transition-colors hover:bg-hover focus-visible:shadow-ring"
                  >
                    <Plus
                      aria-hidden
                      className="size-3.5 shrink-0"
                    />
                    Show {more} more
                  </button>
                ) : null}
              </section>
            );
          })}
        </div>
      </section>
    </TooltipProvider>
  );
}

function Field({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col">
      <h2 className="flex h-7 items-center font-medium text-fg-3 text-sm">{title}</h2>
      {children}
    </section>
  );
}

/** One line of the aside: a state icon, a name, and a value on the right. */
function FieldRow({
  icon,
  name,
  children,
}: {
  icon: ReactNode;
  name: string;
  children?: ReactNode;
}) {
  return (
    <div className="flex h-7 items-center gap-2 [&>svg]:size-3.5 [&>svg]:shrink-0">
      {icon}
      <span className="min-w-0 flex-1 truncate">{name}</span>
      {children}
    </div>
  );
}

const neutralCheck = (
  <CircleCheck
    aria-hidden
    className="text-fg-3"
  />
);
const refused = (
  <CircleX
    aria-hidden
    className="text-danger"
  />
);
const waiting = (
  <CircleDashed
    aria-hidden
    className="text-fg-3"
  />
);

function ReviewerMark({ state }: { state: PullRequestReviewer["state"] }) {
  if (state === "commented") {
    return (
      <MessageCircle
        role="img"
        aria-label="Commented"
        className="size-3.5 shrink-0 text-fg-3"
      />
    );
  }

  return <DecisionMark decision={state === "pending" ? null : state} />;
}

/** The reviewers of one group, hung under its row as a tree. */
function ReviewerTree({ reviewers }: { reviewers: PullRequestReviewer[] }) {
  return (
    <ul className="ml-[6.5px]">
      {reviewers.map((reviewer) => (
        <li
          key={`${reviewer.kind}:${reviewer.name}`}
          className="relative flex h-7 items-center gap-2 pl-4 before:absolute before:top-0 before:left-0 before:h-1/2 before:w-2.5 before:rounded-bl-[5px] before:border-line-strong before:border-b before:border-l after:absolute after:top-1/2 after:left-0 after:h-1/2 after:border-line-strong after:border-l last:after:hidden"
        >
          {reviewer.kind === "team" ? (
            <span className="grid size-[18px] shrink-0 place-items-center rounded-full bg-active text-fg-2">
              <Users
                aria-hidden
                className="size-2.5"
              />
            </span>
          ) : (
            <Avatar
              src={reviewer.avatar_url ?? undefined}
              alt={reviewer.name}
              size={18}
            />
          )}
          <span className="min-w-0 flex-1 truncate">{reviewer.name}</span>
          <ReviewerMark state={reviewer.state} />
        </li>
      ))}
    </ul>
  );
}

/** Failed, pending, skipped, then passed checks, each as wide as its share. */
function ChecksBar({ checks }: { checks: PullRequestChecks }) {
  const segments = [
    { name: "failed", count: checks.failed, className: "bg-danger" },
    { name: "pending", count: checks.pending, className: "bg-warning" },
    { name: "skipped", count: checks.skipped, className: "bg-fg-3 opacity-50" },
    { name: "passed", count: checks.passed, className: "bg-success" },
  ].filter((segment) => segment.count > 0);

  return (
    <span
      role="img"
      aria-label={segments.map((segment) => `${segment.count} ${segment.name}`).join(", ")}
      title={segments.map((segment) => `${segment.count} ${segment.name}`).join(" · ")}
      className="flex h-1 w-14 shrink-0 gap-0.5"
    >
      {segments.map((segment) => (
        <span
          key={segment.name}
          className={cn("min-w-1 rounded-full", segment.className)}
          style={{ flexGrow: segment.count }}
        />
      ))}
    </span>
  );
}

const branchLabels: Record<BranchState, string> = {
  conflicts: "Conflicts",
  behind: "Behind",
  mergeable: "No conflicts",
};

function Lines({ additions, deletions }: { additions: number; deletions: number }) {
  return (
    <span className="flex shrink-0 gap-1.5 text-sm tabular-nums">
      <span className="text-success">+{additions}</span>
      {deletions > 0 ? <span className="text-danger">−{deletions}</span> : null}
    </span>
  );
}

/** A group of files that opens on its paths. */
function FileGroup({ name, files }: { name: string; files: PullRequestFile[] }) {
  if (files.length === 0) {
    return null;
  }

  return (
    <details className="group">
      <summary className="flex h-7 cursor-default list-none items-center gap-1.5 rounded-sm outline-none focus-visible:shadow-ring [&::-webkit-details-marker]:hidden">
        {name}
        <span className="text-fg-3 tabular-nums">{files.length}</span>
        <ChevronRight
          aria-hidden
          className="size-3 text-fg-3 transition-transform group-open:rotate-90"
        />
        <span className="flex-1" />
        <Lines
          additions={files.reduce((sum, file) => sum + file.additions, 0)}
          deletions={files.reduce((sum, file) => sum + file.deletions, 0)}
        />
      </summary>
      <ul className="pb-1">
        {files.map((file) => (
          <li
            key={file.path}
            title={file.path}
            className="flex h-6 items-center gap-2 text-fg-2 text-sm"
          >
            <span className="min-w-0 flex-1 truncate">{file.path.split("/").pop()}</span>
            <Lines
              additions={file.additions}
              deletions={file.deletions}
            />
          </li>
        ))}
      </ul>
    </details>
  );
}

/** The right pane: one pull request, its conversation, its diff and the actions on it. */
export function PullRequestDetail({
  pull,
  detail,
  awaitingReview = false,
  view = "overview",
  onViewChange,
  patches,
  act = async () => {},
  busy = false,
  onOpenLink,
}: {
  pull: PullRequestEntry;
  /** `undefined` while it loads, `null` when GitHub does not return it. */
  detail?: PullRequestDetailData | null;
  /** A review of the viewer is requested. */
  awaitingReview?: boolean;
  view?: PullRequestView;
  onViewChange?: (view: PullRequestView) => void;
  /** The diff view only: `undefined` while it loads, `null` when GitHub does not return it. */
  patches?: PullRequestPatch[] | null;
  act?: PullRequestActions["act"];
  busy?: boolean;
  onOpenLink: (url: string) => void;
}) {
  const actions: PullRequestActions = { act, busy, sourceUrl: pull.url, onOpenLink };
  // The list already knows who decided, so the tree shows before the detail arrives.
  const reviewers: PullRequestReviewer[] =
    detail?.reviewers ??
    pull.reviews.flatMap((review) =>
      review.decision === "review_required"
        ? []
        : [
            {
              name: review.author.login,
              avatar_url: review.author.avatar_url,
              kind: "user",
              state: review.decision,
            },
          ],
    );
  const people = reviewers.filter((reviewer) => reviewer.kind !== "agent");
  const agents = reviewers.filter((reviewer) => reviewer.kind === "agent");
  const status = awaitingReview
    ? "Waiting for your review"
    : pull.review_decision
      ? decisionLabels[pull.review_decision]
      : null;

  return (
    <article
      data-slot="pull-request-detail"
      aria-label="Pull request detail"
      className="@container flex min-h-0 min-w-0 flex-1 flex-col"
    >
      <header
        data-tauri-drag-region
        className="flex h-11 shrink-0 items-center gap-1.5 border-line border-b pr-2 pl-4"
      >
        <span className="truncate text-fg-3">{pull.repository}</span>
        <ChevronRight
          aria-hidden
          className="size-3 shrink-0 text-fg-3"
        />
        <StateIcon pull={pull} />
        <span className="shrink-0 font-medium tabular-nums">#{pull.number}</span>
        <span className="ml-1.5 flex shrink-0 gap-1.5 text-sm tabular-nums">
          <span className="text-success">+{pull.additions}</span>
          <span className="text-danger">−{pull.deletions}</span>
        </span>
        <span className="flex-1" />
        {(["overview", "diff"] as const).map((entry) => (
          <ViewButton
            key={entry}
            data-view={entry}
            aria-pressed={view === entry}
            onClick={() => onViewChange?.(entry)}
            className="h-6 px-2.5 text-md capitalize"
          >
            {entry}
          </ViewButton>
        ))}
        <Button
          size="sm"
          variant="ghost"
          onClick={() => onOpenLink(pull.url)}
          className="text-fg-2"
        >
          Open on GitHub
          <ArrowUpRight />
        </Button>
      </header>
      {view === "diff" ? (
        patches ? (
          <PullRequestDiff
            patches={patches}
            files={detail?.files ?? []}
            threads={detail?.threads ?? []}
            actions={actions}
          />
        ) : (
          <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain p-4">
            {patches === null ? (
              <p
                role="alert"
                className="text-fg-3"
              >
                Could not load the diff.
              </p>
            ) : (
              <div
                aria-hidden
                className="flex flex-col gap-3"
              >
                <Skeleton className="h-9" />
                <Skeleton className="h-40" />
              </div>
            )}
          </div>
        )
      ) : (
        <div className="flex min-h-0 flex-1 @min-[640px]:flex-row flex-col @min-[640px]:gap-6 gap-8 overflow-y-auto overscroll-contain px-6 @min-[640px]:py-10 py-6">
          <div className="min-w-0 @min-[640px]:flex-1">
            <div className="mx-auto flex max-w-[680px] flex-col gap-3">
              <h1 className="text-balance font-semibold text-2xl">
                <Title title={pull.title} />
              </h1>
              <p className="flex min-w-0 items-center gap-1.5 text-fg-3 text-md">
                {pull.author ? (
                  <>
                    <Avatar
                      src={pull.author.avatar_url}
                      alt={pull.author.login}
                      size={18}
                    />
                    <span className="shrink-0 font-medium text-fg-2">{pull.author.login}</span>
                    <span aria-hidden>·</span>
                  </>
                ) : null}
                <code className="shrink-0 font-mono">{pull.base}</code>
                <ArrowLeft
                  role="img"
                  aria-label="from"
                  className="size-3 shrink-0"
                />
                <code className="truncate font-mono">{pull.head}</code>
              </p>
              <div className="mt-3 border-line border-t pt-1 text-[14px] [&_h3]:mt-6 [&_h4]:mt-6 [&_h4]:text-lg [&_h5]:mt-5">
                {pull.body ? (
                  <Markdown
                    body={pull.body}
                    sourceUrl={pull.url}
                    onOpenLink={onOpenLink}
                  />
                ) : (
                  <p className="pt-4 text-fg-3">No description provided.</p>
                )}
              </div>
              {detail ? (
                <div className="mt-6 flex flex-col gap-6 border-line border-t pt-6">
                  <PullRequestTimeline
                    detail={detail}
                    actions={actions}
                  />
                  <PullRequestComposer
                    detail={detail}
                    actions={actions}
                  />
                </div>
              ) : null}
            </div>
          </div>
          <aside
            data-slot="pull-request-aside"
            className="flex @min-[640px]:w-[240px] shrink-0 flex-col gap-3.5"
          >
            <Field title="Status">
              <p className="flex h-7 items-center gap-2">
                <StateIcon
                  pull={pull}
                  decorative
                />
                {detail?.state === "merged"
                  ? "Merged"
                  : detail?.state === "closed"
                    ? "Closed"
                    : pull.is_draft
                      ? "Draft"
                      : "Open"}
                {status ? (
                  <span className="truncate rounded-sm bg-hover px-1.5 py-0.5 text-fg-2 text-sm">
                    {status}
                  </span>
                ) : null}
              </p>
            </Field>
            <Field title="Reviewers">
              {reviewers.length === 0 ? (
                <p className="flex h-7 items-center text-fg-3">No reviewer yet</p>
              ) : null}
              {people.length > 0 ? (
                <>
                  <FieldRow
                    name="Team"
                    icon={
                      pull.review_decision === "approved"
                        ? neutralCheck
                        : pull.review_decision === "changes_requested"
                          ? refused
                          : waiting
                    }
                  >
                    {pull.review_decision ? (
                      <span className="shrink-0 text-fg-3 text-sm">
                        {decisionLabels[pull.review_decision]}
                      </span>
                    ) : null}
                  </FieldRow>
                  <ReviewerTree reviewers={people} />
                </>
              ) : null}
              {agents.length > 0 ? (
                <>
                  <FieldRow
                    name="Agents"
                    icon={neutralCheck}
                  />
                  <ReviewerTree reviewers={agents} />
                </>
              ) : null}
            </Field>
            {detail === undefined ? (
              <Field title="Changes">
                <div
                  aria-hidden
                  className="flex flex-col gap-3 py-1.5"
                >
                  <Skeleton className="h-3.5 w-3/5" />
                  <Skeleton className="h-3.5 w-2/5" />
                </div>
              </Field>
            ) : detail?.checks || detail?.branch ? (
              <Field title="Changes">
                {detail.checks ? (
                  <FieldRow
                    name="Checks"
                    icon={
                      detail.checks.state === "success"
                        ? neutralCheck
                        : detail.checks.state === "failure"
                          ? refused
                          : waiting
                    }
                  >
                    <ChecksBar checks={detail.checks} />
                  </FieldRow>
                ) : null}
                {detail.branch ? (
                  <FieldRow
                    name="Branch"
                    icon={detail.branch === "conflicts" ? refused : neutralCheck}
                  >
                    <span className="shrink-0 text-fg-3 text-sm">
                      {branchLabels[detail.branch]}
                    </span>
                  </FieldRow>
                ) : null}
              </Field>
            ) : null}
            <Field title="Files changed">
              {detail?.files.length ? (
                <>
                  <FileGroup
                    name="Implementation"
                    files={detail.files.filter((file) => !file.test)}
                  />
                  <FileGroup
                    name="Tests"
                    files={detail.files.filter((file) => file.test)}
                  />
                  {detail.file_count > detail.files.length ? (
                    <p className="flex h-6 items-center text-fg-3 text-sm">
                      First {detail.files.length} of {detail.file_count} files
                    </p>
                  ) : null}
                </>
              ) : (
                <p className="flex h-7 items-center gap-2">
                  <span className="flex-1">
                    {pull.changed_files} {pull.changed_files === 1 ? "file" : "files"}
                  </span>
                  <Lines
                    additions={pull.additions}
                    deletions={pull.deletions}
                  />
                </p>
              )}
            </Field>
            {pull.labels.length > 0 ? (
              <Field title="Labels">
                <div className="flex flex-wrap gap-1 pt-1">
                  {pull.labels.map((label) => (
                    <LabelChip
                      key={label.name}
                      name={label.name}
                      color={label.color}
                      className="h-[22px] rounded-full px-2"
                    />
                  ))}
                </div>
              </Field>
            ) : null}
          </aside>
        </div>
      )}
    </article>
  );
}

/** The right pane when the list has nothing to show. */
export function PullRequestEmpty({ children }: { children: ReactNode }) {
  return (
    <div
      data-slot="pull-request-empty"
      className="flex flex-1 flex-col items-center justify-center gap-3 p-6 text-center text-fg-3"
    >
      <GitPullRequest
        aria-hidden
        className="size-6"
      />
      {children}
    </div>
  );
}
