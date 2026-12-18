import {
  Check,
  ChevronRight,
  CircleDashed,
  Eye,
  GitCommitHorizontal,
  GitMerge,
  GitPullRequest,
  GitPullRequestClosed,
  type LucideIcon,
  MessageCircle,
  MessageSquareWarning,
  Plus,
  Search,
  Upload,
} from "lucide-react";
import { Fragment, useId, useMemo, useRef, useState } from "react";
import { Avatar } from "@/components/ui/avatar";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Markdown } from "@/components/ui/markdown";
import { MarkdownEditor } from "@/components/ui/markdown-editor";
import type {
  Author,
  MergeMethod,
  PullRequestAction,
  PullRequestDetail,
  PullRequestEventKind,
  PullRequestFile,
  PullRequestPatch,
  ReviewThread,
} from "@/ipc/bindings.types";
import { commandFor } from "@/keyboard/shortcuts";
import { cn } from "@/lib/cn";

export type PullRequestActions = {
  /** Sends one action. The promise settles when GitHub accepts or refuses it. */
  act: (action: PullRequestAction) => Promise<unknown>;
  busy: boolean;
  sourceUrl: string;
  onOpenLink: (url: string) => void;
};

/** "5m", "3h", "2d", "6w": the list has no room for "ago". */
export function shortAge(date: string) {
  const minutes = Math.max(1, Math.floor((Date.now() - Date.parse(date)) / 60_000));

  if (minutes < 60) {
    return `${minutes}m`;
  }

  if (minutes < 1_440) {
    return `${Math.floor(minutes / 60)}h`;
  }

  const days = Math.floor(minutes / 1_440);

  if (days < 30) {
    return `${days}d`;
  }

  return days < 365 ? `${Math.floor(days / 7)}w` : `${Math.floor(days / 365)}y`;
}

type PatchRow = {
  key: number;
  kind: "meta" | "add" | "del" | "context";
  text: string;
  left: number | null;
  right: number | null;
};

/** Splits a unified diff into rows that know their line number on each side. */
export function patchRows(patch: string): PatchRow[] {
  let left = 0;
  let right = 0;

  return patch.split("\n").map((text, key) => {
    const hunk = /^@@ -(\d+)(?:,\d+)? \+(\d+)/.exec(text);

    if (hunk) {
      left = Number(hunk[1]);
      right = Number(hunk[2]);
    }

    if (hunk || text.startsWith("\\")) {
      return { key, kind: "meta", text, left: null, right: null };
    }

    if (text.startsWith("+")) {
      return { key, kind: "add", text: text.slice(1), left: null, right: right++ };
    }

    if (text.startsWith("-")) {
      return { key, kind: "del", text: text.slice(1), left: left++, right: null };
    }

    return { key, kind: "context", text: text.slice(1), left: left++, right: right++ };
  });
}

const rowTones: Record<PatchRow["kind"], string> = {
  meta: "bg-bg-sunken text-fg-3",
  add: "bg-success-soft",
  del: "bg-danger-soft",
  context: "",
};

const rowMarks: Record<PatchRow["kind"], string> = { meta: "", add: "+", del: "−", context: " " };

function Who({ author }: { author: Author | null }) {
  return (
    <span className="inline-flex min-w-0 shrink-0 items-center gap-1.5 font-medium text-fg-2">
      <Avatar
        src={author?.avatar_url || undefined}
        alt={author?.login ?? "Deleted user"}
        size={18}
      />
      <span className="truncate">{author?.login ?? "Deleted user"}</span>
    </span>
  );
}

const fieldClass =
  "min-h-7 flex-1 resize-none rounded-md bg-transparent px-1.5 py-1 font-sans text-base outline-none placeholder:text-fg-3 focus-visible:shadow-ring";

/** One conversation on a diff line, with its replies. A resolved thread starts closed. */
export function ReviewThreadCard({
  thread,
  hunk = true,
  actions,
}: {
  thread: ReviewThread;
  /** The diff view already shows the lines, so it leaves the hunk out. */
  hunk?: boolean;
  actions: PullRequestActions;
}) {
  const [reply, setReply] = useState("");
  const lines = useMemo(() => patchRows(thread.hunk).slice(-4), [thread.hunk]);

  return (
    <details
      data-slot="review-thread"
      open={!thread.resolved}
      className="group overflow-hidden rounded-lg border border-line bg-bg font-sans"
    >
      <summary className="flex h-8 cursor-default list-none items-center gap-2 bg-bg-sunken px-3 text-sm outline-none focus-visible:shadow-ring [&::-webkit-details-marker]:hidden">
        <ChevronRight
          aria-hidden
          className="size-3 shrink-0 text-fg-3 transition-transform group-open:rotate-90"
        />
        <code
          title={thread.path}
          className="min-w-0 flex-1 truncate font-mono text-fg-2"
        >
          {thread.path.split("/").pop()}
          {thread.line ? `:${thread.line}` : ""}
        </code>
        {thread.outdated ? <span className="shrink-0 text-fg-3">Outdated</span> : null}
        {thread.resolved ? <span className="shrink-0 text-fg-3">Resolved</span> : null}
      </summary>
      {hunk ? (
        <pre className="border-line border-t font-mono text-sm leading-5">
          {lines.map((row) => (
            <div
              key={row.key}
              className={cn(
                "whitespace-pre-wrap px-3 [overflow-wrap:anywhere]",
                rowTones[row.kind],
              )}
            >
              {rowMarks[row.kind]}
              {row.text || " "}
            </div>
          ))}
        </pre>
      ) : null}
      <ol className="flex flex-col gap-3 border-line border-t px-3 pt-3 pb-1">
        {thread.comments.map((comment) => (
          <li
            key={comment.id}
            className="min-w-0"
          >
            <p className="flex items-center gap-1.5 text-fg-3 text-sm">
              <Who author={comment.author} />
              <time dateTime={comment.created_at}>· {shortAge(comment.created_at)}</time>
            </p>
            <Markdown
              body={comment.body}
              sourceUrl={actions.sourceUrl}
              onOpenLink={actions.onOpenLink}
            />
          </li>
        ))}
      </ol>
      {thread.can_reply || thread.can_resolve ? (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void actions.act({ type: "reply", thread: thread.id, body: reply }).then(
              () => setReply(""),
              () => {},
            );
          }}
          className="flex items-end gap-2 border-line border-t p-2"
        >
          {thread.can_reply ? (
            <textarea
              aria-label="Reply"
              rows={reply.split("\n").length}
              value={reply}
              disabled={actions.busy}
              placeholder="Reply…"
              onChange={(event) => setReply(event.target.value)}
              className={fieldClass}
            />
          ) : (
            <span className="flex-1" />
          )}
          {thread.can_resolve ? (
            <Button
              type="button"
              size="sm"
              variant="ghost"
              disabled={actions.busy}
              onClick={() =>
                void actions
                  .act({ type: "resolve", thread: thread.id, resolved: !thread.resolved })
                  .catch(() => {})
              }
            >
              {thread.resolved ? "Unresolve" : "Resolve"}
            </Button>
          ) : null}
          {thread.can_reply ? (
            <Button
              type="submit"
              size="sm"
              disabled={actions.busy || !reply.trim()}
            >
              Reply
            </Button>
          ) : null}
        </form>
      ) : null}
    </details>
  );
}

const events: Record<PullRequestEventKind, { text: string; icon: LucideIcon; tone?: string }> = {
  comment: { text: "commented", icon: MessageCircle },
  approved: { text: "approved these changes", icon: Check, tone: "text-success" },
  changes_requested: {
    text: "requested changes",
    icon: MessageSquareWarning,
    tone: "text-danger",
  },
  reviewed: { text: "reviewed", icon: Eye },
  pending_review: { text: "started a review that is not submitted yet", icon: CircleDashed },
  commit: { text: "committed", icon: GitCommitHorizontal },
  merged: { text: "merged this pull request", icon: GitMerge, tone: "text-success" },
  closed: { text: "closed this pull request", icon: GitPullRequestClosed, tone: "text-danger" },
  reopened: { text: "reopened this pull request", icon: GitPullRequest },
  force_pushed: { text: "force-pushed the branch", icon: Upload },
  ready_for_review: { text: "marked this pull request as ready for review", icon: Eye },
};

/** Comments, reviews with their threads, commits and state changes, oldest first. */
export function PullRequestTimeline({
  detail,
  actions,
}: {
  detail: PullRequestDetail;
  actions: PullRequestActions;
}) {
  return (
    <section
      aria-label="Activity"
      className="flex flex-col gap-4"
    >
      <h2 className="font-medium text-fg-3 text-sm">Activity</h2>
      {detail.timeline.length === 0 ? <p className="text-fg-3">No activity yet.</p> : null}
      <ol
        data-slot="pull-request-timeline"
        className="flex flex-col gap-4"
      >
        {detail.timeline.map((event) => {
          const { text, icon: Icon, tone } = events[event.kind];
          // ponytail: a thread whose review left the last 100 events shows in the diff only.
          const threads = detail.threads.filter((thread) => thread.review === event.id);

          return (
            <li
              key={event.id}
              data-kind={event.kind}
              className="flex min-w-0 flex-col gap-2"
            >
              <p className="flex min-w-0 items-center gap-1.5 text-fg-3 text-sm">
                <Icon
                  aria-hidden
                  className={cn("size-3.5 shrink-0", tone)}
                />
                <Who author={event.author} />
                <span className="min-w-0 truncate">
                  {event.kind === "commit" ? event.body : text}
                </span>
                <time
                  dateTime={event.created_at}
                  className="shrink-0"
                >
                  · {shortAge(event.created_at)}
                </time>
              </p>
              {event.kind === "comment" || (event.kind !== "commit" && event.body) ? (
                <div className="rounded-lg border border-line px-3.5 text-[14px]">
                  <Markdown
                    body={event.body ?? "This comment is hidden."}
                    sourceUrl={actions.sourceUrl}
                    onOpenLink={actions.onOpenLink}
                  />
                </div>
              ) : null}
              {threads.map((thread) => (
                <ReviewThreadCard
                  key={thread.id}
                  thread={thread}
                  actions={actions}
                />
              ))}
            </li>
          );
        })}
      </ol>
    </section>
  );
}

const mergeLabels: Record<MergeMethod, string> = {
  merge: "merge",
  squash: "squash and merge",
  rebase: "rebase and merge",
};

/** The comment editor with every decision the viewer can take on the pull request. */
export function PullRequestComposer({
  detail,
  actions,
}: {
  detail: PullRequestDetail;
  actions: PullRequestActions;
}) {
  const [body, setBody] = useState("");
  const [confirming, setConfirming] = useState(false);
  const pending = detail.pending_review;
  const send = (action: PullRequestAction) =>
    void actions.act(action).then(
      () => setBody(""),
      () => {},
    );
  const comment = () => {
    if (body.trim() || pending) {
      send(
        pending ? { type: "review", event: "comment", body, pending } : { type: "comment", body },
      );
    }
  };

  return (
    <section
      data-slot="pull-request-composer"
      aria-label="Write a comment"
      className="flex flex-col gap-3"
    >
      {pending ? (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          Your line comments are not published yet. Submit a review to publish them.
        </p>
      ) : null}
      <MarkdownEditor
        label="Add a comment"
        value={body}
        disabled={actions.busy}
        placeholder="Leave a comment…"
        onChange={setBody}
        sourceUrl={actions.sourceUrl}
        onOpenLink={actions.onOpenLink}
        onKeyDown={(event) => {
          if (
            !event.nativeEvent.isComposing &&
            commandFor(event.nativeEvent, "comment") === "comment.send"
          ) {
            event.preventDefault();
            event.stopPropagation();
            comment();
          }
        }}
      />
      <div className="flex flex-wrap items-center gap-2">
        {detail.can_close ? (
          <Button
            variant="ghost"
            disabled={actions.busy}
            onClick={() => send({ type: "close" })}
            className="text-fg-2"
          >
            Close pull request
          </Button>
        ) : null}
        {detail.can_reopen ? (
          <Button
            disabled={actions.busy}
            onClick={() => send({ type: "reopen" })}
          >
            Reopen pull request
          </Button>
        ) : null}
        {detail.can_merge ? (
          confirming ? (
            // A merge cannot be undone, so it takes a second click.
            <Button
              variant="primary"
              disabled={actions.busy}
              onBlur={() => setConfirming(false)}
              onClick={() =>
                send({ type: "merge", method: detail.merge_method, head: detail.head })
              }
            >
              Confirm {mergeLabels[detail.merge_method]}
            </Button>
          ) : (
            <Button
              disabled={actions.busy}
              onClick={() => setConfirming(true)}
            >
              <GitMerge />
              Merge
            </Button>
          )
        ) : null}
        <span className="flex-1" />
        {detail.state === "open" && !detail.own ? (
          <>
            <Button
              variant="danger"
              disabled={actions.busy || !(body.trim() || pending)}
              onClick={() => send({ type: "review", event: "request_changes", body, pending })}
            >
              Request changes
            </Button>
            <Button
              disabled={actions.busy}
              onClick={() => send({ type: "review", event: "approve", body, pending })}
            >
              <Check />
              Approve
            </Button>
          </>
        ) : null}
        <Button
          variant="primary"
          disabled={actions.busy || !(body.trim() || pending)}
          onClick={comment}
        >
          {pending ? "Submit review" : "Comment"}
        </Button>
      </div>
    </section>
  );
}

/** Small files open at once. A large one waits for a click, and a generated one shows a notice. */
function opensAt(patch: PullRequestPatch, viewed: boolean) {
  // ponytail: every row of an open file is in the DOM, so a large file starts closed.
  // Virtualize the rows when large diffs feel slow.
  return !viewed && (patch.generated || patch.additions + patch.deletions <= 400);
}

function DiffFile({
  patch,
  viewed,
  onViewedChange,
  sectionRef,
  threads,
  actions,
}: {
  patch: PullRequestPatch;
  /** The "Reviewed" box, which is the "Viewed" box of GitHub. */
  viewed: boolean;
  onViewedChange: (viewed: boolean) => void;
  sectionRef: (section: HTMLElement | null) => void;
  threads: ReviewThread[];
  actions: PullRequestActions;
}) {
  const [open, setOpen] = useState(opensAt(patch, viewed));
  const [shownViewed, setShownViewed] = useState(viewed);
  const [revealed, setRevealed] = useState(false);
  const reviewedId = useId();
  const [draft, setDraft] = useState<{ key: number; body: string } | null>(null);
  const folded = patch.generated && !revealed;
  const rows = useMemo(
    () => (open && !folded && patch.patch ? patchRows(patch.patch) : []),
    [open, folded, patch.patch],
  );

  // A file checked here or on GitHub folds, and one unchecked opens again.
  if (shownViewed !== viewed) {
    setShownViewed(viewed);
    setOpen(opensAt(patch, viewed));
  }

  return (
    <section
      ref={sectionRef}
      data-slot="diff-file"
      data-viewed={viewed || undefined}
      data-generated={patch.generated || undefined}
      aria-label={patch.path}
      className="shrink-0 scroll-mt-4 overflow-hidden rounded-lg border border-line"
    >
      <div className="flex h-9 items-center gap-3 bg-bg-sunken pr-3">
        <h3 className="flex h-full min-w-0 flex-1">
          <button
            type="button"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
            className="flex h-full min-w-0 flex-1 items-center gap-2 pl-3 text-left outline-none focus-visible:shadow-ring"
          >
            <ChevronRight
              aria-hidden
              className={cn("size-3 shrink-0 text-fg-3 transition-transform", open && "rotate-90")}
            />
            <code className="min-w-0 flex-1 truncate font-mono text-sm">
              {patch.previous_path ? `${patch.previous_path} → ` : ""}
              {patch.path}
            </code>
            <span className="flex shrink-0 gap-1.5 text-sm tabular-nums">
              <span className="text-success">+{patch.additions}</span>
              <span className="text-danger">−{patch.deletions}</span>
            </span>
          </button>
        </h3>
        <span className="flex shrink-0 items-center gap-1.5 text-fg-2 text-sm">
          <Checkbox
            id={reviewedId}
            checked={viewed}
            onCheckedChange={(checked) => onViewedChange(checked === true)}
          />
          <label htmlFor={reviewedId}>Reviewed</label>
        </span>
      </div>
      {!open ? null : folded ? (
        <div className="flex items-center gap-3 border-line border-t px-3 py-2 text-fg-3 text-sm">
          <p className="flex-1">Generated files are not shown by default</p>
          <Button
            size="sm"
            onClick={() => setRevealed(true)}
          >
            Show diff
          </Button>
        </div>
      ) : patch.patch ? (
        <div className="border-line border-t font-mono text-sm leading-5">
          {rows.map((row) => {
            const side = row.kind === "del" ? "left" : "right";
            const line = row.kind === "del" ? row.left : row.right;
            const here =
              line === null
                ? []
                : threads.filter(
                    (thread) => !thread.outdated && thread.side === side && thread.line === line,
                  );

            return (
              <Fragment key={row.key}>
                <div
                  data-kind={row.kind}
                  className={cn("group/row flex", rowTones[row.kind])}
                >
                  <span className="w-10 shrink-0 select-none pr-1.5 text-right text-fg-3 tabular-nums">
                    {row.left}
                  </span>
                  <span className="w-10 shrink-0 select-none pr-1.5 text-right text-fg-3 tabular-nums">
                    {row.right}
                  </span>
                  {line === null ? (
                    <span className="w-5 shrink-0" />
                  ) : (
                    <button
                      type="button"
                      aria-label={`Comment on line ${line}`}
                      onClick={() => setDraft({ key: row.key, body: "" })}
                      className="flex w-5 shrink-0 items-center justify-center text-fg-3 opacity-0 outline-none hover:text-fg focus-visible:opacity-100 focus-visible:shadow-ring group-hover/row:opacity-100"
                    >
                      <Plus className="size-3" />
                    </button>
                  )}
                  <span className="min-w-0 flex-1 whitespace-pre-wrap pr-3 [overflow-wrap:anywhere]">
                    {rowMarks[row.kind]}
                    {row.kind === "meta" ? row.text : ` ${row.text}`}
                  </span>
                </div>
                {here.map((thread) => (
                  <div
                    key={thread.id}
                    className="border-line border-y p-2"
                  >
                    <ReviewThreadCard
                      thread={thread}
                      hunk={false}
                      actions={actions}
                    />
                  </div>
                ))}
                {draft?.key === row.key && line !== null ? (
                  <form
                    onSubmit={(event) => {
                      event.preventDefault();
                      void actions
                        .act({ type: "thread", path: patch.path, line, side, body: draft.body })
                        .then(
                          () => setDraft(null),
                          () => {},
                        );
                    }}
                    className="flex items-end gap-2 border-line border-y bg-bg p-2 font-sans"
                  >
                    <textarea
                      // biome-ignore lint/a11y/noAutofocus: the viewer just asked to comment on this line.
                      autoFocus
                      aria-label={`Comment on line ${line}`}
                      rows={Math.max(2, draft.body.split("\n").length)}
                      value={draft.body}
                      disabled={actions.busy}
                      placeholder="Comment on this line…"
                      onChange={(event) => setDraft({ key: row.key, body: event.target.value })}
                      className={fieldClass}
                    />
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      onClick={() => setDraft(null)}
                    >
                      Cancel
                    </Button>
                    <Button
                      type="submit"
                      size="sm"
                      disabled={actions.busy || !draft.body.trim()}
                    >
                      Add review comment
                    </Button>
                  </form>
                ) : null}
              </Fragment>
            );
          })}
        </div>
      ) : (
        <p className="border-line border-t px-3 py-2 text-fg-3 text-sm">
          GitHub sends no text diff for this file.
        </p>
      )}
    </section>
  );
}

/** A Reviewed box the viewer clicked, which GitHub has not sent back yet. */
type Mark = { value: boolean; request: number; confirmed: boolean };

/** The changed files, listed on the left and stacked on the right. A click on a line starts a review comment. */
export function PullRequestDiff({
  patches,
  files,
  threads,
  actions,
}: {
  patches: PullRequestPatch[];
  /** The files of the detail, which say which ones the viewer marked as viewed. */
  files: PullRequestFile[];
  threads: ReviewThread[];
  actions: PullRequestActions;
}) {
  const [query, setQuery] = useState("");
  // Boxes the viewer just clicked, each one held until its own call to GitHub settles.
  const [marks, setMarks] = useState<{ files: PullRequestFile[]; paths: Record<string, Mark> }>({
    files,
    paths: {},
  });
  const requests = useRef(0);
  const sections = useRef(new Map<string, HTMLElement>());

  // Files sent again by GitHub settle the confirmed boxes, and keep the ones still on their way.
  if (marks.files !== files) {
    setMarks({
      files,
      paths: Object.fromEntries(Object.entries(marks.paths).filter(([, mark]) => !mark.confirmed)),
    });
  }

  const viewed = (path: string) =>
    marks.paths[path]?.value ?? files.some((file) => file.path === path && file.viewed);
  const needle = query.trim().toLowerCase();
  const listed = patches.filter((patch) => patch.path.toLowerCase().includes(needle));
  const review = (path: string, next: boolean) => {
    const request = ++requests.current;
    const settle = (confirmed: boolean) =>
      setMarks((current) => {
        if (current.paths[path]?.request !== request) {
          return current;
        }

        const paths = { ...current.paths };

        if (confirmed) {
          paths[path] = { ...paths[path], confirmed };
        } else {
          delete paths[path];
        }

        return { ...current, paths };
      });

    setMarks((current) => ({
      ...current,
      paths: { ...current.paths, [path]: { value: next, request, confirmed: false } },
    }));
    void actions.act({ type: "view", path, viewed: next }).then(
      () => settle(true),
      () => settle(false),
    );
  };

  return (
    <div
      data-slot="pull-request-diff"
      className="flex min-h-0 flex-1"
    >
      <nav
        aria-label="Changed files"
        className="flex w-60 shrink-0 flex-col gap-2 overflow-y-auto overscroll-contain border-line border-r p-3"
      >
        <Input
          icon={<Search aria-hidden />}
          aria-label="Filter files"
          placeholder="Filter files…"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          className="w-full shrink-0"
        />
        <ul className="flex flex-col">
          {listed.map((patch) => {
            const slash = patch.path.lastIndexOf("/");
            const reviewed = viewed(patch.path);

            return (
              <li key={patch.path}>
                <button
                  type="button"
                  data-slot="diff-file-link"
                  data-viewed={reviewed || undefined}
                  title={patch.path}
                  onClick={() =>
                    sections.current.get(patch.path)?.scrollIntoView({ block: "start" })
                  }
                  className="flex h-7 w-full items-center gap-1.5 rounded-sm px-1.5 text-left text-sm outline-none hover:bg-hover focus-visible:shadow-ring"
                >
                  {reviewed ? (
                    <Check
                      role="img"
                      aria-label="Reviewed"
                      className="size-3 shrink-0 text-success"
                    />
                  ) : null}
                  <span className={cn("shrink-0", reviewed && "text-fg-3")}>
                    {patch.path.slice(slash + 1)}
                  </span>
                  <span className="min-w-0 flex-1 truncate text-fg-3">
                    {patch.path.slice(0, Math.max(slash, 0))}
                  </span>
                  <span className="flex shrink-0 gap-1 tabular-nums">
                    <span className="text-success">+{patch.additions}</span>
                    <span className="text-danger">−{patch.deletions}</span>
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      </nav>
      <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-y-auto overscroll-contain p-4">
        {patches.length === 0 ? <p className="text-fg-3">No file changed.</p> : null}
        {patches.map((patch) => (
          <DiffFile
            key={patch.path}
            patch={patch}
            viewed={viewed(patch.path)}
            onViewedChange={(next) => review(patch.path, next)}
            sectionRef={(section) => {
              if (section) {
                sections.current.set(patch.path, section);
              } else {
                sections.current.delete(patch.path);
              }
            }}
            threads={threads.filter((thread) => thread.path === patch.path)}
            actions={actions}
          />
        ))}
      </div>
    </div>
  );
}
