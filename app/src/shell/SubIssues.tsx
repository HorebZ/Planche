import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useIssueLink } from "@/board/useIssueLink";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { SubIssueList, SubIssuePickerForm, SubIssuesSection } from "@/components/ui/sub-issues";
import {
  commands,
  type SubIssues as Progress,
  type SubIssueChange,
  type SubIssuePage,
} from "@/ipc/bindings.types";
import { boardAccountEpoch, errorMessage } from "@/ipc/queries";
import { IssuePublication } from "./IssuePublication";

export function IssueSubIssues({
  account,
  content,
  repository,
  offline,
  summary,
}: {
  account: string;
  content: string;
  repository: string;
  offline: boolean;
  summary?: Progress | null;
}) {
  const client = useQueryClient();
  const [expanded, setExpanded] = useState(false);
  const [picker, setPicker] = useState(false);
  const [url, setUrl] = useState("");
  const openIssue = useIssueLink(account);
  const key = ["sub-issues", account, content];
  const pendingKey = [...key, "pending"];
  const hierarchy = useInfiniteQuery({
    queryKey: [...key, "pages"],
    enabled: expanded && !offline,
    initialPageParam: null as string | null,
    getNextPageParam: (page: SubIssuePage, _pages, _pageParam, seen) =>
      page.next_cursor && !seen.includes(page.next_cursor) ? page.next_cursor : undefined,
    networkMode: "always",
    staleTime: 0,
    queryFn: async ({ pageParam, signal }) => {
      const result = await commands.getSubIssues(account, content, pageParam);
      signal.throwIfAborted();

      return result;
    },
  });
  const pending = useQuery({
    queryKey: pendingKey,
    enabled: expanded && !offline,
    networkMode: "always",
    staleTime: 0,
    queryFn: async ({ signal }) => {
      const result = await commands.subIssueChangePending(account, content);
      signal.throwIfAborted();

      return result;
    },
  });
  const lookup = useMutation({
    mutationFn: (url: string) => commands.resolveSubIssueCandidate(account, url),
    networkMode: "always",
  });
  const mutation = useMutation({
    mutationFn: async (change: SubIssueChange) => {
      const outcome = await commands.dispatchIssueIntent(account, {
        type: "change_sub_issue",
        content_id: content,
        change,
      });

      if (outcome.type === "rejected") {
        throw outcome.error;
      }
    },
    networkMode: "always",
    onMutate: () => boardAccountEpoch(client),
    onSettled: (_result, _error, _change, epoch) => {
      if (boardAccountEpoch(client) === epoch) {
        void client.invalidateQueries({ queryKey: pendingKey });
      }
    },
    onSuccess: (_result, change, epoch) => {
      if (boardAccountEpoch(client) === epoch && change.type === "attach") {
        setPicker(false);
        setUrl("");
        lookup.reset();
      }
    },
  });

  const page = offline || hierarchy.isError ? undefined : hierarchy.data?.pages[0];
  const issues = page
    ? [
        ...new Map(
          hierarchy.data?.pages.flatMap((page) =>
            page.children.map((issue) => [issue.id, issue] as const),
          ),
        ).values(),
      ]
    : [];
  const candidate = lookup.variables === url.trim() ? lookup.data : undefined;
  const busy = Boolean(pending.data) || mutation.isPending;
  const problem = offline
    ? "Sub-issues are unavailable offline."
    : hierarchy.error
      ? errorMessage(hierarchy.error)
      : null;

  return (
    <SubIssuesSection
      expanded={expanded}
      onToggle={() => setExpanded(!expanded)}
      summary={page?.summary ?? summary}
    >
      {problem ? (
        <div className="space-y-2">
          <p
            role="status"
            className="text-fg-3 text-sm"
          >
            {problem}
          </p>
          {!offline && (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => void hierarchy.refetch()}
            >
              Retry sub-issues
            </Button>
          )}
        </div>
      ) : page ? (
        <>
          {mutation.error && !picker && (
            <p
              role="alert"
              className="text-danger text-sm"
            >
              {errorMessage(mutation.error)}
            </p>
          )}
          <SubIssueList
            parent={page.parent}
            issues={issues}
            total={page.summary.total}
            hasMore={hierarchy.hasNextPage}
            loadingMore={hierarchy.isFetchingNextPage}
            editable={page.can_manage}
            busy={busy}
            onMore={() => void hierarchy.fetchNextPage()}
            onOpen={openIssue}
            onMove={(issue, anchor, before) =>
              mutation.mutate({ type: "move", child: issue.id, anchor: anchor.id, before })
            }
            onDetach={(issue) => mutation.mutate({ type: "detach", child: issue.id })}
            actions={
              <>
                <Dialog
                  open={picker}
                  onOpenChange={setPicker}
                >
                  <DialogTrigger asChild>
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={busy}
                    >
                      Add existing sub-issue
                    </Button>
                  </DialogTrigger>
                  <DialogContent>
                    <SubIssuePickerForm
                      url={url}
                      onUrlChange={(value) => {
                        setUrl(value);
                        lookup.reset();
                        mutation.reset();
                      }}
                      candidate={candidate}
                      parent={content}
                      pending={busy || lookup.isPending}
                      error={
                        mutation.error
                          ? errorMessage(mutation.error)
                          : lookup.error
                            ? errorMessage(lookup.error)
                            : undefined
                      }
                      onLookup={() => {
                        mutation.reset();
                        lookup.mutate(url.trim());
                      }}
                      onAttach={() =>
                        candidate &&
                        mutation.mutate({
                          type: "attach",
                          child: candidate.issue.id,
                          expected_parent: candidate.parent?.id ?? null,
                        })
                      }
                    />
                  </DialogContent>
                </Dialog>
                <IssuePublication
                  account={account}
                  context={`child:${content}`}
                  repository={repository}
                  parent={content}
                  disabled={busy}
                />
              </>
            }
          />
        </>
      ) : (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          Loading sub-issues…
        </p>
      )}
    </SubIssuesSection>
  );
}
