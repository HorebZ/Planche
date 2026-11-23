import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useIssueLink } from "@/board/useIssueLink";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import {
  DependenciesSection,
  DependencyList,
  DependencyPicker,
} from "@/components/ui/issue-dependencies";
import {
  commands,
  type DependencyDirection,
  type DependencyIssue,
  type DependencyPage,
} from "@/ipc/bindings.types";
import { boardAccountEpoch, dependencyKey, errorMessage } from "@/ipc/queries";

export function IssueDependencies({
  account,
  content,
  repository,
  offline,
}: {
  account: string;
  content: string;
  repository: string;
  offline: boolean;
}) {
  const [expanded, setExpanded] = useState(false);
  const pending = useQuery({
    queryKey: [...dependencyKey(account, content), "pending"],
    enabled: expanded && !offline,
    networkMode: "always",
    queryFn: async ({ signal }) => {
      const result = await commands.issueDependencyPending(account, content);
      signal.throwIfAborted();
      return result;
    },
  });

  return (
    <DependenciesSection
      expanded={expanded}
      onToggle={() => setExpanded(!expanded)}
    >
      {offline ? (
        <p
          role="status"
          className="text-fg-3 text-sm"
        >
          Dependencies are unavailable offline.
        </p>
      ) : (
        expanded && (
          <>
            {pending.data && (
              <p
                role="status"
                className="text-fg-3 text-sm"
              >
                Dependency change pending…
              </p>
            )}
            {(["blocked_by", "blocking"] as const).map((direction) => (
              <Direction
                key={direction}
                account={account}
                content={content}
                repository={repository}
                direction={direction}
                pending={pending.data === true}
              />
            ))}
          </>
        )
      )}
    </DependenciesSection>
  );
}

function Direction({
  account,
  content,
  repository,
  direction,
  pending,
}: {
  account: string;
  content: string;
  repository: string;
  direction: DependencyDirection;
  pending: boolean;
}) {
  const client = useQueryClient();
  const openIssue = useIssueLink(account);
  const [picker, setPicker] = useState(false);
  const [repo, setRepo] = useState(repository);
  const [query, setQuery] = useState("");
  const blockedBy = direction === "blocked_by";
  const title = blockedBy ? "Blocked by" : "Blocking";
  const pickerTitle = blockedBy ? "Add blocker" : "Add blocked issue";
  const queryKey = dependencyKey(account, content);

  const pages = useInfiniteQuery({
    queryKey: [...queryKey, direction],
    initialPageParam: null as null | string,
    getNextPageParam: (page: DependencyPage, _pages, _previous, seen) =>
      page.next_cursor && !seen.includes(page.next_cursor) ? page.next_cursor : undefined,
    networkMode: "always",
    retry: false,
    refetchOnMount: "always",
    queryFn: async ({ signal, pageParam }) => {
      const result = await commands.getIssueDependencies(account, content, direction, pageParam);
      signal.throwIfAborted();
      return result;
    },
  });

  const search = useMutation({
    networkMode: "always",
    mutationFn: ({ value, repository }: { value: string; repository: string | null }) =>
      commands.findIssueDependencies(account, repository, value),
  });
  const edit = useMutation({
    networkMode: "always",
    mutationFn: async ({ other, add }: { other: string; add: boolean }) => {
      const result = await commands.dispatchIssueIntent(account, {
        type: "change_dependency",
        content_id: content,
        change: { direction, other, add },
      });
      if (result.type === "rejected") {
        throw result.error;
      }
    },
    onMutate: () => boardAccountEpoch(client),
    onSettled: (_result, _error, _change, epoch) => {
      if (boardAccountEpoch(client) === epoch) {
        void client.invalidateQueries({ queryKey: [...queryKey, "pending"] });
      }
    },
    onSuccess: (_result, change, epoch) => {
      if (boardAccountEpoch(client) === epoch && change.add) {
        setPicker(false);
        setQuery("");
        search.reset();
      }
    },
  });

  const lists = pages.isError && !pages.isFetchNextPageError ? [] : (pages.data?.pages ?? []);
  const entries = [
    ...new Map(
      lists.flatMap((page) => page.issues.map((entry) => [entry.issue.id, entry] as const)),
    ).values(),
  ];
  const unavailable =
    lists.some((page) => page.inaccessible) ||
    (!pages.hasNextPage && lists.some((page) => page.total > entries.length));
  const canManage = lists[0]?.can_manage === true;
  const busy = pending || edit.isPending;
  const canWrite = (entry: DependencyIssue) => canManage && (blockedBy || entry.can_manage);
  const error = pages.error ?? (!picker ? edit.error : null);
  const results =
    search.variables?.value === query.trim() &&
    search.variables?.repository === (/^https?:/i.test(query.trim()) ? null : repo.trim())
      ? search.data
      : undefined;

  return (
    <DependencyList
      title={title}
      entries={entries}
      unavailable={unavailable}
      loading={pages.isPending}
      hasMore={pages.hasNextPage}
      loadingMore={pages.isFetchingNextPage}
      error={error ? errorMessage(error) : undefined}
      onMore={() => void pages.fetchNextPage()}
      onOpen={openIssue}
      onRemove={(entry) => edit.mutate({ other: entry.issue.id, add: false })}
      canRemove={canWrite}
      busy={busy}
      actions={
        canManage ? (
          <Dialog
            open={picker}
            onOpenChange={(open) => {
              setPicker(open);
              search.reset();
              edit.reset();
            }}
          >
            <DialogTrigger asChild>
              <Button
                size="sm"
                variant="secondary"
                disabled={busy}
              >
                {pickerTitle}
              </Button>
            </DialogTrigger>
            <DialogContent>
              <DependencyPicker
                title={pickerTitle}
                repository={repo}
                query={query}
                results={results}
                pending={search.isPending || busy}
                error={
                  edit.error || search.error ? errorMessage(edit.error ?? search.error) : undefined
                }
                onRepository={(value) => {
                  setRepo(value);
                  search.reset();
                }}
                onQuery={(value) => {
                  setQuery(value);
                  search.reset();
                }}
                onSearch={() => {
                  edit.reset();
                  const value = query.trim();
                  search.mutate({
                    value,
                    repository: /^https?:/i.test(value) ? null : repo.trim(),
                  });
                }}
                onAdd={(entry) => edit.mutate({ other: entry.issue.id, add: true })}
                canAdd={(entry) =>
                  canWrite(entry) &&
                  entry.issue.id !== content &&
                  !entries.some((existing) => existing.issue.id === entry.issue.id)
                }
              />
            </DialogContent>
          </Dialog>
        ) : lists.length > 0 ? (
          <span className="text-fg-3 text-xs">Read-only</span>
        ) : null
      }
    />
  );
}
