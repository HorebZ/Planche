import { useDroppable } from "@dnd-kit/core";
import { SortableContext, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useCallback, useEffect, useMemo, useRef } from "react";
import { BoardColumn, BoardColumnScroll } from "@/components/ui/board-column";
import type { DisplayProperty } from "@/components/ui/display-menu";
import { CardPlaceholder } from "@/components/ui/issue-card";
import type { Column as BoardColumnData, ItemId } from "@/ipc/bindings.types";
import { useUi } from "@/stores/ui";
import { Card } from "./Card";
import { type DraftSubmit, NewDraft } from "./NewDraft";
import { statusTone } from "./statusTone";

const GAP = 8;

/** Where a lifted card would land in this column. `index` counts the cards without it. */
export type Landing = { index: number; height: number; fromHere: boolean };

type ColumnProps = {
  readOnly?: boolean;
  hiddenProperties?: DisplayProperty[];
  column: BoardColumnData;
  projectId: string;
  index: number;
  /** The lifted card, shown here as a ghost when it comes from this column. */
  activeId: ItemId | null;
  landing: Landing | null;
  onCreateDraft: DraftSubmit;
};

type Row =
  | { kind: "card"; card: BoardColumnData["cards"][number] }
  | { kind: "placeholder"; height: number };

/** A column whose cards scroll inside it. Only the cards in view are mounted. */
export function Column({
  column,
  projectId,
  index,
  activeId,
  landing,
  onCreateDraft,
  hiddenProperties,
  readOnly = false,
}: ColumnProps) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const { setNodeRef } = useDroppable({ id: `column:${index}` });
  const cardRows = useMemo<Row[]>(
    () => column.cards.map((card) => ({ kind: "card", card })),
    [column.cards],
  );
  const landingIndex = landing?.index;
  const landingHeight = landing?.height;
  const rows = useMemo<Row[]>(() => {
    if (landingIndex === undefined || landingHeight === undefined) {
      return cardRows;
    }

    // Count the landing index among the cards without the lifted one, which stays as a ghost.
    const others = column.cards.filter((c) => c.item_id !== activeId);
    const before = others[landingIndex];
    const at = before ? column.cards.indexOf(before) : column.cards.length;
    const cards = cardRows.slice();

    cards.splice(at, 0, { kind: "placeholder", height: landingHeight });

    return cards;
  }, [column.cards, cardRows, landingIndex, landingHeight, activeId]);
  const sortableItems = useMemo(() => column.cards.map((card) => card.item_id), [column.cards]);
  const getItemKey = useCallback(
    (index: number) => {
      const row = rows[index];

      return row.kind === "card" ? row.card.item_id : "placeholder";
    },
    [rows],
  );
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 86,
    gap: GAP,
    overscan: 3,
    // Keep a revealed card above the scroll viewport's bottom fade.
    scrollPaddingEnd: 32,
    getItemKey,
  });
  const selectedId = useUi((s) =>
    column.cards.some((card) => card.item_id === s.selectedId) ? s.selectedId : null,
  );
  const revealId = useUi((s) => s.revealId);
  const drafting = useUi((s) =>
    s.overlay?.type === "draft" && s.overlay.column === column.option_id ? s.overlay.editor : null,
  );

  // A selection out of view mounts its card first, so the card can take the focus.
  useEffect(() => {
    if (activeId && !revealId) {
      return;
    }

    const id = revealId ?? selectedId;
    const at = rows.findIndex((row) => row.kind === "card" && row.card.item_id === id);

    if (at >= 0) {
      virtualizer.scrollToIndex(at, { align: "auto" });
    }
  }, [activeId, selectedId, rows, virtualizer, revealId]);

  const incoming = landing != null && !landing.fromHere;

  return (
    <BoardColumn
      ref={setNodeRef}
      data-column-index={index}
      status={statusTone(column.color, column.name)}
      name={column.name}
      count={column.cards.length}
      onAddDraft={
        readOnly
          ? undefined
          : () => useUi.getState().open({ type: "draft", column: column.option_id })
      }
      dropTarget={incoming}
      empty={column.cards.length === 0 && !incoming && !drafting}
      className="h-full"
    >
      {drafting && !readOnly ? (
        <NewDraft
          key={drafting}
          projectId={projectId}
          column={column.option_id}
          onSubmit={onCreateDraft}
        />
      ) : null}
      <SortableContext
        items={sortableItems}
        strategy={verticalListSortingStrategy}
      >
        <BoardColumnScroll ref={scrollRef}>
          <div
            className="relative w-full"
            style={{ height: virtualizer.getTotalSize() }}
          >
            {virtualizer.getVirtualItems().map((item) => {
              const row = rows[item.index];

              return (
                <div
                  key={item.key}
                  data-index={item.index}
                  ref={virtualizer.measureElement}
                  className="absolute top-0 left-0 w-full"
                  style={{ transform: `translateY(${item.start}px)` }}
                >
                  {row.kind === "card" ? (
                    <Card
                      readOnly={readOnly}
                      status={statusTone(column.color, column.name)}
                      card={row.card}
                      hiddenProperties={hiddenProperties}
                      ghost={row.card.item_id === activeId}
                      selected={row.card.item_id === selectedId}
                    />
                  ) : (
                    <CardPlaceholder height={row.height} />
                  )}
                </div>
              );
            })}
          </div>
        </BoardColumnScroll>
      </SortableContext>
    </BoardColumn>
  );
}
