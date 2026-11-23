import { useQuery } from "@tanstack/react-query";
import { cardData } from "@/board/Card";
import { DependencyKanban } from "@/components/ui/dependency-kanban";
import type { DisplayProperty } from "@/components/ui/display-menu";
import { commands, type ItemContent } from "@/ipc/bindings.types";
import { dependencyBoardKey, errorMessage } from "@/ipc/queries";

export function DependencyView({
  account,
  source,
  sourceId,
  items,
  offline,
  selected,
  hiddenProperties,
  onOpen,
  onSelect,
}: {
  account: string;
  source: "project" | "repository";
  sourceId: string;
  items: { id: string; content: ItemContent }[];
  offline: boolean;
  selected: string | null;
  hiddenProperties?: DisplayProperty[];
  onOpen: (id: string) => void;
  onSelect: (id: string) => void;
}) {
  const ids = [
    ...new Set(items.flatMap(({ content }) => (content.kind === "issue" ? [content.id] : []))),
  ].sort();
  const result = useQuery({
    queryKey: [...dependencyBoardKey(account, source, sourceId), ids],
    enabled: Boolean(account) && !offline && ids.length > 0,
    networkMode: "always",
    retry: false,
    refetchOnMount: "always",
    queryFn: async ({ signal }) => {
      const data = await commands.getDependencyBoard(account, ids);
      signal.throwIfAborted();
      return data;
    },
  });

  const classifications = new Map(
    offline || result.isError
      ? []
      : result.data?.issues.map(({ id, classification }) => [id, classification] as const),
  );
  const warning = offline
    ? "Offline · Dependency data could not be verified."
    : result.error
      ? errorMessage(result.error)
      : result.data?.warning;
  return (
    <DependencyKanban
      cards={items.map(({ id, content }) => ({
        id,
        card: cardData(content),
        classification:
          content.kind === "draft" || content.kind === "pull_request"
            ? { status: "not_applicable" }
            : content.kind === "redacted"
              ? { status: "unverified" }
              : (classifications.get(content.id) ?? { status: "unverified" }),
      }))}
      selected={selected}
      hiddenProperties={hiddenProperties}
      checking={!offline && ids.length > 0 && result.isFetching}
      warning={warning ?? undefined}
      onRetry={!offline && warning ? () => void result.refetch() : undefined}
      onOpen={onOpen}
      onSelect={onSelect}
    />
  );
}
